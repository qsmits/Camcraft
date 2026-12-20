//! Interval arithmetic on the spans an exact carried read keeps (#1805):
//! clip, join and subtract `(lo, hi)` intervals along one ray.
//! Provenance: plain interval subtraction.

use super::carry_history::Span;

pub(super) fn intersect_with_span(spans: &[Span], bound: Span) -> Vec<Span> {
    spans
        .iter()
        .filter_map(|&(a, b)| {
            let (lo, hi) = (a.max(bound.0), b.min(bound.1));
            (lo < hi).then_some((lo, hi))
        })
        .collect()
}

pub(super) fn joined(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        if let Some(last) = out.last_mut()
            && span.0 <= last.1
        {
            last.1 = last.1.max(span.1);
        } else {
            out.push(span);
        }
    }
    out
}

pub(super) fn minus(spans: Vec<Span>, remove: Span) -> Vec<Span> {
    let mut out = Vec::new();
    for (lo, hi) in spans {
        if remove.1 <= lo || remove.0 >= hi {
            out.push((lo, hi));
            continue;
        }
        if remove.0 > lo {
            out.push((lo, remove.0));
        }
        if remove.1 < hi {
            out.push((remove.1, hi));
        }
    }
    out
}
