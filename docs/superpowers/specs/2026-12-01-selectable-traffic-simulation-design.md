# Selectable traffic simulation

## Intent
Extend the existing traffic visualizer with local-only account selection, moving request amounts, synchronized charge popups and simulated balance depletion.

## Approach
Reuse the existing topology, dialog, account badges and charge animation. A deterministic display-only simulation engine owns integer-micro balances, pending requests and expiring completion effects. Real gateway state, live events, real balances and replay remain independent. No native changes, dependencies, persistence, commits or publication.

Alternatives considered: extending frame-only random routes cannot reliably synchronize money and arrivals; a backend simulator would introduce unnecessary real-data risks. The local engine is the implementation default, not an explicitly user-selected architecture.

## Behavior and defaults
- Settings dialog exposes all available pool accounts (demo accounts still fill the existing twelve-row fallback), select all/clear, starting USD balance, minimum/maximum USD request amounts and global requests per second.
- Defaults: balance 999, request amount range 10–99, global rate 3 requests/second; rate range 0.5–20. Monetary inputs accept at most two decimals, balance/range-endpoint limits 0.01–1000000, with minimum <= maximum.
- Starting balance, amount range and participants are fixed during a run; rate stays editable. Restart resets the same run to its initial balances. Stop restores current real data.
- Round-robin dispatch only to selected accounts with available funds and concurrency capacity. Reserve in-flight costs, settle on arrival, clamp the final request to the unreserved remainder. Each dispatch samples inclusive whole cents once from the configured range; a per-run PRNG state keeps React state updates deterministic and existing request amounts stable. Integer micros prevent drift and overdraft.
- Each request takes 650ms, carries its amount along the topology and produces a matching 1700ms minus-amount popup on arrival. Zero balance is red with an accessible exhausted label and receives no further requests.
- Keep simulated account ordering stable with selected accounts first, including exhausted ones. Preserve overflow controls and compact layout.
- Hidden documents pause logical time without catch-up; stop, replay and unmount dispose timers and effects. Exhaustion leaves zero balances visible and eventually releases the timer.
- Respect reduced motion, dark mode, keyboard control and dialog focus restoration.

## Validation
Pure engine tests cover selection, exact depletion, concurrency reservations, fairness, rate and input validity. Component tests cover settings, flight/arrival synchronization, live isolation, reset, hidden-tab pause and cleanup. Run the complete frontend suite, typecheck/build, and inspect the local fixture at compact and desktop sizes.

## Approved follow-up: amount-driven funny simulation sounds
- Optional and off by default; four locally synthesized styles: motorcycle rev, rubber duck, coins, spring boing.
- The actual settled amount normalized to the configured range controls pitch/timbre/intensity. Equal endpoints use midpoint intensity; final clipped charges clamp to the low end.
- Sound coincides with arrival/deduction, never dispatch. No historical replay when enabling or changing styles.
- Shared settings and inline controls: enable, style, volume (default 20%), preview. Unsupported/blocked audio reports a localized nonfatal status.
- AudioContext is created/resumed only from user gestures. Maximum four concurrent voices, at least 90ms between triggers; excess sounds are dropped, never queued.
- Stop/reset/replay/mute/background/unmount immediately stop voices. Page-local configuration; no dependencies, network assets, real traffic, or real account writes.
