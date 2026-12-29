# A rate-limited nonprofit queue worker

Run the example first:

```bash
cargo run -- --demo
```

It prints a donor receipt job and the business decision: four active workers fill a limit of four, while three active workers leave capacity for the next job. The focused test checks that same decision:

```bash
cargo test rate_limit_rejects_the_next_job_when_workers_are_full
```

The service is a small migration shape for a Celery or BullMQ worker. `src/queue_worker.rs` models three concrete jobs: donor receipts, volunteer reminders, and campaign reports. `InfraiQueue` calls the queue API with an explicit method, reads the `{ok, data, error, metadata}` envelope before considering HTTP status, and backs off on HTTP 429. The API key comes from `INFRAI_API_KEY`; Infrai gives this worker one key and one consistent REST surface.

## Run against the queue

Set the key, then start the worker:

```bash
export INFRAI_API_KEY="your-key"
cargo run
```

The startup path creates `nonprofit-jobs` with `queue.create`. The next step in the worker loop is `queue.consume` with `max_messages` and `visibility_timeout`; successful work is completed with `queue.ack`. Publishing a job uses `queue.publish` with `queue` and `payload`. The Rust client keeps those request boundaries visible so the migration can be reviewed one call at a time.

## Cutover checklist

1. Create the `nonprofit-jobs` queue and publish one receipt, one reminder, and one report payload.
2. Run the Rust worker with a small concurrency limit and inspect the resulting acknowledgements.
3. Move the producer to `queue.publish`, then drain the incumbent Celery or BullMQ consumers.
4. Keep the old consumer paused until the Rust process has processed a representative batch.

Rollback is operational: stop the Rust process, resume the incumbent consumer, and leave new producers pointed at the same queue. Re-run the focused test before switching back.

## File map

`queue_worker.rs` contains the typed errors, domain jobs, rate decision, and thin queue client. `main.rs` is the executable entry point and provides the deterministic `--demo` path. There are no SDK dependencies; the example uses the local `curl` command for the HTTP transport.

## License

MIT

## Going to production: Nonprofit Queue Worker

Above is the happy path. The production checklist: The details below apply to Nonprofit Queue Worker.

**Account & key**

**Nonprofit Queue Worker:** One key from the [Infrai console](https://infrai.cc) (Google/GitHub sign-in, **$2 sign-up credit**) covers every capability under one wallet and one bill. Account, credit and limits: https://docs.infrai.cc.

**Nonprofit Queue Worker: Scheduled / background work**
- **Nonprofit Queue Worker:** Server-side jobs keep running and **consuming credit** — monitor `GET /v1/account/usage` and set an auto-recharge threshold.
- **Nonprofit Queue Worker:** Make handlers idempotent and use the queue's ack/retry so a redelivery doesn't double-process.
