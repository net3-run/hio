# hio_ctrl

Single-core `!Send` asynchronous control primitives for `hio`:

- `ExpBackoff`, `BackoffState`, `AbortableBackoff`, `cas_backoff_dur`, `cas_backoff_wait`: fully jittered exponential backoff policies bounded by an optional `Instant` deadline and cooperative `AbortToken`.
- `WindowRateLimiter`: keyed sliding-window rate limiter operating on caller-supplied nanosecond timestamps.
- `SingleFlight`, `FlightLead`: intrusive single-core request coalescing over `hio_sync::Notify`.
- `DeadlineCheck`, `DeadlineElapsed`: monotonic non-consuming deadline checks, clamping, and remaining-time helpers.
