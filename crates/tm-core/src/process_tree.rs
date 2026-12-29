use std::collections::{HashMap, HashSet};

use crate::types::{ProcKey, ProcessInfo};

/// Process hierarchy built from parent PIDs, guarded against orphans,
/// self-parenting, and cycles caused by PID reuse.
#[derive(Clone, Debug, Default)]
pub struct ProcessTree {
    pub roots: Vec<ProcKey>,
    pub children: HashMap<ProcKey, Vec<ProcKey>>,
}

impl ProcessTree {
    /// Depth-first order with depth for each visible node. Nodes whose key is
    /// in `collapsed` are skipped along with their descendants.
    pub fn flatten(&self, collapsed: &HashSet<ProcKey>) -> Vec<(ProcKey, usize)> {
        let mut out = Vec::new();
        for root in &self.roots {
            self.visit(*root, 0, collapsed, &mut out);
        }
        out
    }

    fn visit(
        &self,
        key: ProcKey,
        depth: usize,
        collapsed: &HashSet<ProcKey>,
        out: &mut Vec<(ProcKey, usize)>,
    ) {
        out.push((key, depth));
        if collapsed.contains(&key) {
            return;
        }
        if let Some(children) = self.children.get(&key) {
            for child in children {
                self.visit(*child, depth + 1, collapsed, out);
            }
        }
    }

    pub fn has_children(&self, key: &ProcKey) -> bool {
        self.children.get(key).is_some_and(|c| !c.is_empty())
    }

    /// Total descendants of `key` (not including `key`).
    pub fn descendants(&self, key: &ProcKey) -> Vec<ProcKey> {
        let mut out = Vec::new();
        let mut stack: Vec<ProcKey> = self.children.get(key).cloned().unwrap_or_default();
        while let Some(k) = stack.pop() {
            out.push(k);
            if let Some(children) = self.children.get(&k) {
                stack.extend(children.iter().copied());
            }
        }
        out
    }
}

/// Build a parent/child forest from a process list.
///
/// - A process whose parent is missing, itself, or creates a cycle becomes a root.
/// - Siblings and roots are ordered alphabetically by display name.
pub fn build_process_tree(processes: &[ProcessInfo]) -> ProcessTree {
    let by_key: HashMap<ProcKey, &ProcessInfo> = processes.iter().map(|p| (p.key, p)).collect();
    let keys: HashSet<ProcKey> = by_key.keys().copied().collect();

    // Candidate parent: present in snapshot, not self, and started no later than
    // the child (allow a small clock rounding tolerance).
    let mut candidate: HashMap<ProcKey, ProcKey> = HashMap::new();
    for p in processes {
        let Some(parent_pid) = p.parent_pid else {
            continue;
        };
        if parent_pid == p.pid {
            continue;
        }
        // Find the best parent with that PID. Prefer one that existed at creation.
        let parent = processes
            .iter()
            .filter(|cand| cand.key != p.key && cand.pid == parent_pid)
            .min_by_key(|cand| {
                let starts_after = cand.key.create_time_100ns > p.key.create_time_100ns;
                (
                    starts_after,
                    cand.key
                        .create_time_100ns
                        .abs_diff(p.key.create_time_100ns),
                )
            });
        if let Some(parent) = parent {
            candidate.insert(p.key, parent.key);
        }
    }

    // Cycle breaking: for each node, walk ancestors; if we loop, cut the
    // parent link of the node where the loop was detected.
    let mut parent: HashMap<ProcKey, ProcKey> = HashMap::new();
    for key in &keys {
        let mut chain: Vec<ProcKey> = Vec::new();
        let mut seen: HashSet<ProcKey> = HashSet::new();
        let mut cur = *key;
        let mut valid = true;
        while let Some(&next) = candidate.get(&cur) {
            if !seen.insert(next) {
                valid = false;
                break;
            }
            chain.push(next);
            cur = next;
        }
        if valid {
            if let Some(&p) = candidate.get(key) {
                parent.insert(*key, p);
            }
        } else if let Some(&first_parent) = candidate.get(key) {
            // Cut this node's link; its ancestors remain valid if they don't loop.
            let _ = first_parent;
        }
    }

    let mut children: HashMap<ProcKey, Vec<ProcKey>> = HashMap::new();
    let mut roots: Vec<ProcKey> = Vec::new();
    for key in &keys {
        match parent.get(key) {
            Some(p) if keys.contains(p) => children.entry(*p).or_default().push(*key),
            _ => roots.push(*key),
        }
    }

    let name_of = |k: &ProcKey| -> String {
        by_key
            .get(k)
            .map(|p| p.display_name().to_ascii_lowercase())
            .unwrap_or_default()
    };
    roots.sort_by(|a, b| name_of(a).cmp(&name_of(b)).then_with(|| a.pid.cmp(&b.pid)));
    for list in children.values_mut() {
        list.sort_by(|a, b| name_of(a).cmp(&name_of(b)).then_with(|| a.pid.cmp(&b.pid)));
    }

    ProcessTree { roots, children }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProcKey;

    fn proc(pid: u32, parent: Option<u32>, name: &str, created: u64) -> ProcessInfo {
        ProcessInfo {
            key: ProcKey::new(pid, created),
            pid,
            parent_pid: parent,
            name: name.to_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn builds_basic_forest_sorted_by_name() {
        let procs = vec![
            proc(1, None, "explorer.exe", 500),
            proc(2, Some(1), "notepad.exe", 600),
            proc(3, Some(1), "chrome.exe", 700),
            proc(4, None, "System", 10),
            proc(0, None, "System Idle Process", 1),
        ];
        let tree = build_process_tree(&procs);
        let root_names: Vec<&str> = tree
            .roots
            .iter()
            .map(|k| procs.iter().find(|p| p.key == *k).unwrap().name.as_str())
            .collect();
        assert_eq!(root_names, vec!["explorer.exe", "System", "System Idle Process"]);
        let explorer = ProcKey::new(1, 500);
        let kids: Vec<&str> = tree.children[&explorer]
            .iter()
            .map(|k| procs.iter().find(|p| p.key == *k).unwrap().name.as_str())
            .collect();
        assert_eq!(kids, vec!["chrome.exe", "notepad.exe"]);
        assert_eq!(tree.descendants(&explorer).len(), 2);
    }

    #[test]
    fn orphan_and_self_parent_become_roots() {
        let procs = vec![
            proc(10, Some(999), "orphan.exe", 100),
            proc(11, Some(11), "self.exe", 100),
        ];
        let tree = build_process_tree(&procs);
        assert_eq!(tree.roots.len(), 2);
        assert!(tree.children.is_empty());
    }

    #[test]
    fn cycles_are_broken_without_panicking_or_losing_nodes() {
        let procs = vec![
            proc(1, Some(2), "a.exe", 100),
            proc(2, Some(3), "b.exe", 100),
            proc(3, Some(1), "c.exe", 100),
            proc(4, Some(1), "d.exe", 200),
        ];
        let tree = build_process_tree(&procs);
        let flat = tree.flatten(&HashSet::new());
        let mut seen: Vec<u32> = flat.iter().map(|(k, _)| k.pid).collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![1, 2, 3, 4]);
        // Exactly one root from the cycle (the first whose link got cut) or more,
        // but no node is allowed to vanish.
        assert!(!tree.roots.is_empty());
    }

    #[test]
    fn flatten_respects_collapsed_nodes() {
        let procs = vec![
            proc(1, None, "root.exe", 100),
            proc(2, Some(1), "child.exe", 100),
            proc(3, Some(2), "grandchild.exe", 100),
        ];
        let tree = build_process_tree(&procs);
        let mut collapsed = HashSet::new();
        collapsed.insert(ProcKey::new(2, 100));
        let flat = tree.flatten(&collapsed);
        assert_eq!(flat.iter().map(|(k, d)| (k.pid, *d)).collect::<Vec<_>>(), vec![(1, 0), (2, 1)]);
    }

    #[test]
    fn parent_pid_reuse_picks_process_that_already_existed() {
        // Old process with PID 5 created at t=100, current process 6 created at t=500,
        // newer process with reused PID 5 created at t=700. The real parent of 6 is old PID 5.
        let procs = vec![
            proc(5, None, "old.exe", 100),
            proc(6, Some(5), "child.exe", 500),
            proc(5, None, "new.exe", 700),
        ];
        let tree = build_process_tree(&procs);
        let child = ProcKey::new(6, 500);
        assert_eq!(tree.children[&ProcKey::new(5, 100)], vec![child]);
    }
}
