+++
title = "Order Pipeline v2"
subtitle = "Cut p99 settlement latency from 4.2 s to under 400 ms"
kit = "frisket"
page = "letter"
kind = "rfc"

[meta]
author = "Tarek Nawara"
status = "Accepted"
date = "2026-12-29"
reviewers = "Storage & Payments"
+++

# Summary {#summary}

This RFC replaces the polling settlement worker with an event-driven ledger queue. See @sec:arch
and @fig:pipeline for the full flow and 50~ms ingest budget.

::: callout { role = decision, title = "TL;DR" }
Rollout is reversible per tenant with zero schema breaking changes and [Accepted]{ badge = jade }
sign-off from storage owners.
:::

# Architecture {#arch}

Incoming orders land on a partitioned write-ahead log (`wal.orders.v2`) and fan out to settlement
workers over bounded lease windows. Every retry is keyed by deterministic idempotency tokens so
double-settlement is impossible even across regional failovers.

::: figure pipeline { src = "figures/pipeline.toml", caption = "End-to-end order pipeline" }

## Latency Targets {#targets}

| Stage | Current p99 | Target p99 | Status |
| --- | ---: | ---: | --- |
| Ingest | 180~ms | 40~ms | [On track]{ badge = jade } |
| Risk check | 320~ms | 80~ms | [On track]{ badge = jade } |
| Settlement | 3900~ms | 280~ms | [At risk]{ badge = orange } |

## Rollout Checklist {#rollout}

1. Shadow-write 5% of read-only traffic for 48 hours and verify zero ledger drift.
2. Enable dual-path reconciliation alerts for any tenant exceeding 350~ms p99.
3. Flip write leadership per region and retire the legacy polling cron.
