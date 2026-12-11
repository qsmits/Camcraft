#!/bin/bash
# Mutation check of the S3 refusal arms: each mutation must turn its pin red.
# usage: bash mut.sh    (run in the repo root; restores each file after its run)
G=crates/geometry/src/step/threads.rs
M=crates/app/src/modeled_threads.rs
D=crates/app/src/project/modeled_threads_dto.rs
mut() { # <file> <perl from> <perl to> <cargo args...>
  f="$1"; from="$2"; to="$3"; shift 3
  perl -0pi -e "s|$from|$to|" "$f"
  if git diff --quiet -- "$f"; then echo "MUT-NOT-APPLIED: $f :: $from"; return; fi
  if cargo "$@" > mut.out 2>&1; then echo "MUT-SURVIVED: $f :: $from"; else echo "MUT-KILLED: $f :: $from"; fi
  git checkout -- "$f"
}
GT="test -p camcraft-geometry --lib"
mut $G 'if !import\.sheets\.is_empty\(\) \{' 'if false {' test -p camcraft-geometry --test step_threads a_sheet
mut $G 'read\.notes\.push\(format!\("STEP: the modeled threads were not checked \(\{why\}\)"\)\);' 'let _ = why;' test -p camcraft-geometry --test step_threads a_sheet
mut $G 'ThreadCause::NotFullCircle => refuse\("cut by another feature"\)' 'ThreadCause::NotFullCircle => b1.push(String::new())' test -p camcraft-geometry --lib each_cause
mut $G 'EndKind::Chamfer => refuse\("cone entry, not built yet"\)' 'EndKind::Chamfer => {}' test -p camcraft-geometry --lib each_end_kind
mut $G 'if !f\.through \{' 'if false {' test -p camcraft-geometry --lib each_end_kind
mut $G 'if f\.helix\.is_none\(\) \{' 'if false {' test -p camcraft-geometry --lib a_find_without
mut $G 'EndKind::General \| EndKind::Missing => refuse' 'EndKind::General | EndKind::Missing => drop' test -p camcraft-geometry --lib each_end_kind
mut $G 'the scan was cancelled' 'the scan ended' test -p camcraft-geometry --lib a_cancelled_scan
mut $G 'the mesh is open' 'the mesh is shut' test -p camcraft-geometry --lib an_open_mesh
mut $G 'the detector refused the mesh' 'the detector is fine' test -p camcraft-geometry --lib a_mesh_that_the_detector
mut $G 'assumed_mm: import\.assumed_mm' 'assumed_mm: None' test -p camcraft-geometry --lib the_unit_that_was
mut $G 'base = base\.saturating_add\(mesh\.triangles\.len\(\)\);' 'base = base;' test -p camcraft-geometry --test step_threads a_file_with_two_solids
mut $M 'current: s\.rev == rev && s\.len == len' 'current: true' test -p camcraft-app --test commands_undo model_threads
mut $M 'ranges_valid: s\.rev == rev && s\.len == len' 'ranges_valid: true' test -p camcraft-app --test commands_undo model_threads
mut $M 'if !self\.keep \{' 'if true {' test -p camcraft-app --test commands_undo model_threads
mut $M 'is_none\(\) \{\n        return Read::NotStep' 'is_some() {\n        return Read::NotStep' test -p camcraft-app --test commands_undo model_threads
mut $M '\} else if !self\.found\.unverified\.is_empty\(\) \{' '} else if false {' test -p camcraft-app --test commands_undo model_threads
mut crates/app/src/commands/update_model.rs 'self\.threads\.invert\(world, &entity\);' '' test -p camcraft-app --test commands_undo model_threads
mut crates/app/src/commands/update_model.rs 'self\.threads = self\.threads\.keeping\(\);' '' test -p camcraft-app --test commands_undo model_threads
mut crates/app/src/commands/delete_entity.rs 'crate::modeled_threads::put_raw\(world, &entity, self\.threads\.as_ref\(\)\);' '' test -p camcraft-app --test commands_undo model_threads
mut crates/app/src/mcp/thread_tools.rs '"replaceable": f\.not_replaceable\.is_none\(\) && ranges_valid,' '"replaceable": f.not_replaceable.is_none(),' test -p camcraft-app --test commands_undo model_threads
mut crates/app/src/mcp/reimport_changes.rs 'out\["modeled_threads"\] = json!\(record\.threads\.len\(\)\);' 'out["modeled_threads"] = json!(0);' test -p camcraft-app --test mcp model_threads::the_plate
mut $D 'if !\(norm > 0\.5 && norm < 2\.0\) \{' 'if false {' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'if ranges_fit\(&out, len\) \{ Ok\(out\) \}' 'if true { Ok(out) }' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'Some\(_\) => return Err\("has a hand that is not right or left"\),' 'Some(_) => None,' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'if self\.assumed_mm\.is_some_and\(\|m\| !\(m\.is_finite\(\) && m > 0\.0\)\) \{' 'if false {' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D '\|p\| p <= 0\.0' '|p| false' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'self\.starts > 64' 'false' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'self\.major_mm >= self\.minor_mm' 'true' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'self\.major_mm <= DIAMETER_MAX_MM' 'true' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'self\.bottom <= self\.top' 'true' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'self\.minor_mm > 0\.0' 'true' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'texts\.any\(\|s\| long\(s\)\)' 'false' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 's\.len\(\) > 16 \* TEXT_MAX' 'false' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'if self\.threads\.len\(\) > FINDS_MAX \{' 'if false {' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'self\.causes\.len\(\) > LIST_MAX' 'false' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'self\.unverified\.len\(\) > LIST_MAX' 'false' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut $D 'if r\.len\(\) > LIST_MAX \{' 'if false {' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut crates/geometry/src/thread_scan.rs 'r\.start < r\.end && ' '' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut crates/app/src/project/modeled_threads_dto.rs 'crate::modeled_threads::put_loaded\(world, entity, dto\.rev, dto\.len, record\);' '' test -p camcraft-app --test commands_undo model_threads::the_record_rides
mut crates/app/src/project/modeled_threads_dto.rs 'assumed_mm: record\.assumed_mm,' 'assumed_mm: None,' test -p camcraft-app --test commands_undo model_threads::the_record_rides
mut crates/app/src/project/modeled_threads_dto.rs 'if value\.is_object\(\) \{' 'if true {' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
mut crates/app/src/project/modeled_threads_dto.rs 'pub threads: Vec<FoundDto>,' '#[serde(default)] pub threads: Vec<FoundDto>,' test -p camcraft-app --test commands_undo model_threads::a_record_that_is_not_valid
echo MUT-DONE
