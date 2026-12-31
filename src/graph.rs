use crate::model::{ImportKind, SourceFile};
use std::collections::{BTreeMap, BTreeSet};

pub fn find_file_cycles(files: &[SourceFile]) -> Vec<Vec<String>> {
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in files {
        let mut targets = BTreeSet::new();
        for imp in &f.imports {
            if imp.kind == ImportKind::Internal {
                if let Some(r) = &imp.resolved {
                    targets.insert(r.clone());
                }
            }
        }
        adj.insert(f.path.clone(), targets.into_iter().collect());
    }

    let mut index = 0usize;
    let mut indices: BTreeMap<String, usize> = BTreeMap::new();
    let mut low: BTreeMap<String, usize> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();
    let mut on_stack: BTreeSet<String> = BTreeSet::new();
    let mut comps: Vec<Vec<String>> = Vec::new();

    fn strongconnect(
        v: &str,
        adj: &BTreeMap<String, Vec<String>>,
        index: &mut usize,
        indices: &mut BTreeMap<String, usize>,
        low: &mut BTreeMap<String, usize>,
        stack: &mut Vec<String>,
        on_stack: &mut BTreeSet<String>,
        comps: &mut Vec<Vec<String>>,
    ) {
        indices.insert(v.to_string(), *index);
        low.insert(v.to_string(), *index);
        *index += 1;
        stack.push(v.to_string());
        on_stack.insert(v.to_string());

        let neighbours = adj.get(v).cloned().unwrap_or_default();
        for w in neighbours {
            if !indices.contains_key(&w) {
                strongconnect(&w, adj, index, indices, low, stack, on_stack, comps);
                let lw = *low.get(&w).unwrap();
                let lv = *low.get(v).unwrap();
                if lw < lv {
                    low.insert(v.to_string(), lw);
                }
            } else if on_stack.contains(&w) {
                let iw = *indices.get(&w).unwrap();
                let lv = *low.get(v).unwrap();
                if iw < lv {
                    low.insert(v.to_string(), iw);
                }
            }
        }

        if low.get(v) == indices.get(v) {
            let mut comp = Vec::new();
            while let Some(w) = stack.pop() {
                on_stack.remove(&w);
                comp.push(w.clone());
                if w == v {
                    break;
                }
            }
            comp.sort();
            comps.push(comp);
        }
    }

    let keys: Vec<String> = adj.keys().cloned().collect();
    for v in keys {
        if !indices.contains_key(&v) {
            strongconnect(&v, &adj, &mut index, &mut indices, &mut low, &mut stack, &mut on_stack, &mut comps);
        }
    }

    let mut cycles: Vec<Vec<String>> = comps
        .into_iter()
        .filter(|c| c.len() > 1 || (c.len() == 1 && adj.get(&c[0]).map(|v| v.contains(&c[0])).unwrap_or(false)))
        .collect();
    cycles.sort();
    cycles
}
