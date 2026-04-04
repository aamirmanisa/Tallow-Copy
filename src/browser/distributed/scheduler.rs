//! Work distribution for distributed browser pool.
//!
//! Pull-based: shards work across nodes proportional to idle slots.

use super::coordinator::ClusterState;

/// Distributes work across cluster nodes.
pub struct WorkDistributor {
    self_node_id: String,
}

impl WorkDistributor {
    pub fn new(node_id: String) -> Self {
        Self { self_node_id: node_id }
    }

    /// Shard a list of URLs across nodes proportional to their idle capacity.
    /// Returns vec of (url_slice, node_id) assignments.
    pub fn shard_work<'a>(&self, urls: &'a [String], state: &ClusterState) -> Vec<(&'a [String], String)> {
        let total_idle = state.total_idle() as usize;
        if total_idle == 0 || urls.is_empty() {
            return vec![(urls, self.self_node_id.clone())];
        }

        let mut assignments = Vec::new();
        let mut offset = 0;

        for node in state.nodes.values() {
            if node.idle_slots == 0 || offset >= urls.len() { continue; }
            let share = (urls.len() * node.idle_slots as usize) / total_idle;
            let share = share.max(1).min(urls.len() - offset);
            let end = (offset + share).min(urls.len());
            assignments.push((&urls[offset..end], node.node_id.clone()));
            offset = end;
        }

        // Assign remainder to self
        if offset < urls.len() {
            assignments.push((&urls[offset..], self.self_node_id.clone()));
        }

        assignments
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::coordinator::NodeInfo;
    use std::net::SocketAddr;

    fn addr(port: u16) -> SocketAddr {
        format!("127.0.0.1:{port}").parse().unwrap()
    }

    #[test]
    fn shard_work_proportional() {
        let mut state = ClusterState::new();

        state.update_heartbeat(NodeInfo {
            node_id: "n1".into(),
            addr: addr(5000),
            active_browsers: 3,
            idle_slots: 2,
            max_browsers: 5,
        });

        state.update_heartbeat(NodeInfo {
            node_id: "n2".into(),
            addr: addr(5001),
            active_browsers: 3,
            idle_slots: 2,
            max_browsers: 5,
        });

        let urls: Vec<String> = (0..10).map(|i| format!("https://example.com/{i}")).collect();
        let dist = WorkDistributor::new("n1".into());
        let assignments = dist.shard_work(&urls, &state);

        // All URLs should be assigned
        let total_assigned: usize = assignments.iter().map(|(slice, _)| slice.len()).sum();
        assert_eq!(total_assigned, 10);

        // Should have at least 2 shards (one per node)
        assert!(assignments.len() >= 2, "expected at least 2 shards, got {}", assignments.len());
    }

    #[test]
    fn shard_work_empty_cluster_assigns_to_self() {
        let state = ClusterState::new();
        let urls = vec!["https://example.com".to_string()];
        let dist = WorkDistributor::new("self-node".into());
        let assignments = dist.shard_work(&urls, &state);

        assert_eq!(assignments.len(), 1);
        assert_eq!(assignments[0].0.len(), 1);
        assert_eq!(assignments[0].1, "self-node");
    }
}
