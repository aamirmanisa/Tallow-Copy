# Distributed Tallow cluster — Redis backend + N workers

This doc explains how to run **one shared job queue consumed by N workers**
using the feature-gated `RedisQueueBackend` (`src/browser/job_queue.rs`), and
how to orchestrate that fleet on Kubernetes.

The Redis backend is **opt-in**. A stock Tallow build has zero Redis
dependencies and CI (no Redis server) is unaffected. Enable it only where you
run a real Redis.

---

## 1. Build with the feature

```bash
# Stock build — no redis dep, no RedisQueueBackend compiled (default).
cargo build --release

# Distributed build — pulls the `redis` client + compiles RedisQueueBackend.
cargo build --release --features redis-backend
```

- `redis-backend` is an optional Cargo feature (`Cargo.toml`), default OFF.
- `RedisQueueBackend` is gated by `#[cfg(feature = "redis-backend")]` in
  `src/browser/job_queue.rs`.

## 2. Run a Redis server

```bash
# Local
redis-server --port 6379

# Optional: RedisBloom for approximate dedup (BF.ADD / BF.EXISTS)
# Use a Redis image that bundles the module, e.g. redis/redis-stack-server.

# Kubernetes (quick)
kubectl apply -f - <<'EOF'
apiVersion: v1
kind: Service
metadata: { name: tallow-redis-master, namespace: tallow }
spec:
  clusterIP: None
  selector: { app: tallow-redis }
  ports: [{ port: 6379 }]
EOF
```

## 3. Wire the queue in code

The backend implements the **same interface** as `SqliteStorageQueueBackend`
and is wired into `JobQueue` the same way:

```rust,no_run
// src/browser/job_queue.rs
use tallow::browser::job_queue::{JobQueue, RedisQueueBackend};
use std::sync::Arc;

let url = std::env::var("TALLOW_REDIS_URL")
    .unwrap_or_else(|_| "redis://127.0.0.1:6379".into());

let backend = RedisQueueBackend::new(&url)?.connect()?;   // fail fast if Redis down
let queue = JobQueue::new(100_000)
    .with_visibility_timeout(std::time::Duration::from_secs(120))
    .with_redis_backend(Arc::new(backend));

// Every worker runs this exact construction. They all attach to the same
// Redis keys, so they share one queue, one URL-dedup set, and one reclaim space.
```

Alternatively call the backend directly:
`RedisQueueBackend::enqueue/dequeue/ack/nack/reclaim_expired/dead_letters/requeue_dead/url_seen/stats`.

## 4. Launch N workers

Each worker is a stateless process that loops:
`dequeue("worker-<hostname>", visibility)` → do the job → `ack` or `nack`.

```bash
# Launch N workers on N machines / pods; ALL must share TALLOW_REDIS_URL.
TALLOW_REDIS_URL=redis://192.168.1.10:6379 tallow worker &   # worker 1
TALLOW_REDIS_URL=redis://192.168.1.10:6379 tallow worker &   # worker 2
# ... worker N
```

Distributed guarantees come from Redis, not from any shared process:

| Guarantee                    | How Redis provides it                                        |
|------------------------------|--------------------------------------------------------------|
| Cross-worker URL dedup       | `SADD` on the `seen` set (exact) or `BF.ADD` (bloom) returns 0 if the URL already exists — the job is not double-inserted. |
| Visibility-timeout lease     | `dequeue` atomically moves a job `pending→inflight` in one Lua script, stamping `lease_expires_at`. Only one racing worker wins. |
| Crash reclaim                | `reclaim_expired` re-queues any `inflight` job whose lease lapsed. |
| ack / nack / dead-letter     | `ack` completes; `nack` retries with backoff or moves to the `dead` set at `max_attempts`. |

Each worker should also run a periodic `reclaim_expired()` loop (e.g. every
`visibility_timeout/2`) so a crashed worker's jobs come back quickly.

## 5. Kubernetes orchestration

Manifests live in `.github/k8s/`:

| File                          | Purpose                                                     |
|-------------------------------|-------------------------------------------------------------|
| `tallow-worker-configmap.yaml`| Env vars: `TALLOW_REDIS_URL`, queue prefix, dedup mode, visibility, concurrency, `RUST_LOG`. |
| `tallow-worker-deployment.yaml`| Stateless worker `Deployment` + headless `Service`. **`spec.replicas` = N workers.** |
| `tallow-worker-hpa.yaml`      | `HorizontalPodAutoscaler` scaling `spec.replicas` between `minReplicas`/`maxReplicas` on CPU (and optionally a custom queue-depth metric). |

```bash
kubectl create namespace tallow
kubectl apply -f .github/k8s/tallow-worker-configmap.yaml
kubectl apply -f .github/k8s/tallow-worker-deployment.yaml   # N=3 by default
kubectl apply -f .github/k8s/tallow-worker-hpa.yaml
kubectl scale deployment/tallow-worker --replicas=10          # or let the HPA do it
```

Tune `N` two ways:
- statically: `kubectl scale deployment/tallow-worker --replicas=N`, or
- dynamically: let the HPA rewrite `spec.replicas` from queue depth / CPU.

### HPA on queue depth (recommended for queue-driven scraping)

The most direct signal is **how many jobs are pending** (`ZCARD <prefix>pending`).
Expose that as a metric (Prometheus exporter or KEDA Redis trigger), then set the
`External`/`ExternalMetric` target in the HPA (see the commented block in
`tallow-worker-hpa.yaml`). Scale-up on a deep queue beats scaling on CPU because
it reacts before workers saturate.

## 6. Key env vars (documented in the ConfigMap)

| Var                        | Meaning                                             |
|----------------------------|-----------------------------------------------------|
| `TALLOW_REDIS_URL`         | Redis URL all workers share.                        |
| `TALLOW_QUEUE_PREFIX`      | Redis key prefix (default `tallow:q:`).             |
| `TALLOW_DEDUP_MODE`        | `exact` (SET) or `bloom` (RedisBloom).              |
| `TALLOW_VISIBILITY_TIMEOUT_SECS` | Lease length before a job is reclaimable.     |
| `TALLOW_MAX_ATTEMPTS`      | Retries before dead-lettering.                      |
| `TALLOW_WORKER_CONCURRENCY`| Jobs in flight per Pod (worker threads).            |

## 7. Ops notes / pitfalls

- **Visibility timeout** must exceed the longest job, or a slow worker's job is
  reclaimed mid-run and executed twice (at-least-once, not exactly-once).
- **Redis persistence** (AOF/RDB) matters: the queue is only as durable as Redis.
  Use a managed/highly-available Redis for production; consider a replica for
  failover (point workers at the master).
- The `meta:<id>` hashes + `pending`/`inflight`/`dead` zsets are the full state;
  `FLUSHDB`/key expiry clears the queue. Set an idle TTL policy carefully.
- Bloom mode trades exactness for memory: two different URLs can rarely collide,
  causing a rare false duplicate — acceptable for very large, memory-bound sets.
- No `git commit` made by the implementing agent; manifests/docs are plain YAML/MD.
