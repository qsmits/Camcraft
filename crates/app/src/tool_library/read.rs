//! Strict library import and read-only recovery of individual tools.
//! Provenance: CamCraft's own library format and project validators.

use super::*;
use crate::schema::DocumentComponent;
use std::collections::HashMap;

/// Read a library file's text. The whole file is checked before anything
/// is returned: malformed JSON, a wrong format tag or version, a missing
/// or empty name, a name twice, a definition that does not parse, or a
/// tool `Tool::is_sane` refuses each refuse the whole file, naming the
/// tool. Accepts the envelope or the bare `[{name, definition}]` array
/// (what MCP's `get_job` lists), so either can be pasted into a file.
pub fn parse_tool_library(text: &str) -> Result<Vec<LibraryTool>, String> {
    read(text, false).map(|(tools, _)| tools)
}

/// Only the My tools display can recover rows. Keep shared metadata strict
/// and omit every occurrence of an ambiguous name, including the first.
pub(crate) fn read(text: &str, recover: bool) -> Result<(Vec<LibraryTool>, Option<String>), String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("not a tool library (bad JSON: {e})"))?;
    let mut version: Option<u64> = None;
    let rows = match &root {
        Value::Array(rows) => rows,
        Value::Object(o) => {
            match o.get("format").and_then(Value::as_str) {
                Some(FORMAT) => {}
                Some(other) => return Err(format!("not a tool library: format is '{other}', not '{FORMAT}'")),
                None => return Err(format!("not a tool library: no \"format\": \"{FORMAT}\"")),
            }
            match o.get("version").and_then(Value::as_u64) {
                Some(
                    VERSION | LEFT_HAND_VERSION | CUTTING_STEPS_VERSION | HOLDER_REF_VERSION | CUTTER_VERSION
                        | TIP_FORM_VERSION | CUTTER_HAND_VERSION | ASSEMBLY_VERSION | HOLE_KINDS_VERSION | SPOT_KINDS_VERSION
                        | MAX_CHIP_LOAD_VERSION,
                ) => version = o.get("version").and_then(Value::as_u64),
                Some(v) => {
                    return Err(format!(
                        "tool library version {v} is not supported (this build reads {VERSION} to {MAX_CHIP_LOAD_VERSION})"
                    ));
                }
                None => return Err("not a tool library: no \"version\"".into()),
            }
            // #8342: absent, null or "mm" is mm; any other value, text or not, refuses by name.
            match o.get("units") {
                None | Some(Value::Null) => {}
                Some(Value::String(u)) if u == "mm" => {}
                Some(Value::String(u)) => return Err(format!("tool library units '{u}' are not supported (lengths are mm)")),
                Some(other) => return Err(format!("tool library units {other} are not a unit word (lengths are mm)")),
            }
            o.get("tools")
                .and_then(Value::as_array)
                .ok_or("not a tool library: no \"tools\" array")?
        }
        _ => return Err("not a tool library: expected an object or an array".into()),
    };
    let table = assembly::read_table(&root, version)?;
    let mut counts = HashMap::new();
    for name in rows.iter().filter_map(|row| row.get("name")?.as_str()).map(str::trim) {
        let count = counts.entry(name).or_insert(0_usize);
        *count = count.saturating_add(1);
    }
    let mut out = Vec::with_capacity(rows.len());
    let mut warning = None;
    for (i, row) in rows.iter().enumerate() {
        let duplicate = row.get("name").and_then(Value::as_str).is_some_and(|s| counts.get(s.trim()).copied().unwrap_or_default() > 1);
        match read_row(i, row, duplicate, &table, version) {
            Ok(tool) => out.push(tool),
            Err(why) if recover => {
                warning.get_or_insert(why);
            }
            Err(why) => return Err(why),
        }
    }
    if out.is_empty() {
        return Err(warning.unwrap_or_else(|| "the tool library holds no tools".into()));
    }
    if let Err(why) = assembly::refuse_unused(&table, &out.iter().filter_map(|t| t.assembly.as_ref()).collect::<Vec<_>>()) {
        if !recover {
            return Err(why);
        }
        warning.get_or_insert(why);
    }
    Ok((out, warning))
}

fn read_row(i: usize, row: &Value, duplicate: bool, table: &[DocumentComponent], version: Option<u64>) -> Result<LibraryTool, String> {
    let n = i.saturating_add(1);
    let name = row
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("tool #{n} has no name"))?;
    if let Some(why) = camcraft_tools::tool_name::refusal(name) {
        return Err(why);
    }
    if duplicate {
        return Err(format!("tool '{name}' appears twice in the library"));
    }
    let def = row.get("definition").ok_or_else(|| format!("tool '{name}' has no definition"))?;
    let tool = project::tool_from_json(def).map_err(|e| format!("tool '{name}': {e}"))?;
    if let Some(why) = tool.torch_refusal() {
        return Err(format!("tool '{name}' is refused: {why}"));
    }
    // #1186: the rule the tool breaks, by name.
    if let Some(why) = tool.why_not_sane() {
        return Err(format!("tool '{name}' is refused: {why}"));
    }
    let number = match row.get("number") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let n = v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("tool '{name}': invalid tool number"))?;
            Some(n)
        }
    };
    let body = read_body(def, &tool, name)?;
    let cutter = read_cutter(def, &tool, name)?;
    let (assembly, body) = assembly::read_assembly(def, name, tool.kind, table, version, body)?;
    if let Some(a) = &assembly {
        crate::tool_body::drill_chuck::stack_fit(name, tool.shank_d, &a.stack, table)?;
    }
    Ok(LibraryTool {
        name: name.to_owned(),
        tool,
        body,
        number,
        renumber_on_clash: true,
        cutter,
        assembly,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_names_are_never_offered_and_unsupported_versions_stay_shut() {
        let tool = crate::tools::catalog().into_iter().next().expect("tool").1;
        let row = |name| json!({"name": name, "definition": project::tool_to_json(&tool)});
        let rows = [row("Mill"), row("Other"), row(" Mill ")];
        let text = json!(rows).to_string();
        assert!(parse_tool_library(&text).is_err());
        let (shown, warning) = read(&text, true).expect("one readable tool");
        assert!(warning.is_some_and(|why| why.contains("Mill")));
        assert_eq!(shown.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Other"]);
        let newer = json!({"format": FORMAT, "version": 999, "tools": rows});
        assert!(read(&newer.to_string(), true).is_err());
    }
}
