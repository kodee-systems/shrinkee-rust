# Changelog

## 1.0.1 — 2027-01-02

- The README says that 100 API images a month are free without a card, and what they cost after that
- The error table names `API_FREE_LIMIT_REACHED` and `API_EMAIL_NOT_CONFIRMED`
- No change in behaviour

## 1.0.0 — 2026-12-30, first public release

- One image per request
- `process`, `optimize`, `resize`, and `whoami`
- `process_many` with a concurrency limit
- WebP, AVIF, JPEG, PNG, and JPEG XL
- Retries on 429 and 503, and an idempotency key on each call
