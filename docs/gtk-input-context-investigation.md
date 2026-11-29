# GTK input-context churn investigation

## Scope and limits

This investigation follows the laptop handoff for Nostr VPN 4.1.23. The laptop
was not accessed. No installed GUI, VPN daemon, IBus process or NixOS
configuration was changed. The source fix targets the current Linux GTK shell.

GitHub's `v4.1.23` release and tag both identify source commit
`b056e3adef4eb5a5ea98ac1b06bb745a568fc976`. The affected status builder and refresh
decision are present there and in the inspected current baseline
`6199d8cea1ac72182a972d9b0a3bdcf5d8a9ef94`. The laptop's repackaged executable
was not downloaded or matched byte-for-byte to either source tree.

The handoff establishes two upstream IBus cleanup defects. It does not establish
an application-side subscription leak. This investigation does not change that
conclusion or replace the IBus fixes.

## Demonstrated source path

1. `linux/src/main/startup.rs` requests a core refresh every two seconds and
   drains completed snapshots every 250 milliseconds.
2. `crates/nostr-vpn-app-core/src/ffi/helpers.rs::peer_link_text` includes the
   peer's current RTT in its human-readable status string. Both direct and
   mesh paths can contain this value.
3. `ffi/runtime_service.rs::peer_status_text` and
   `ffi/runtime_network.rs::participant_state` put that string in
   `NativeParticipantState.status_text`. The same status builder also embeds
   relative handshake/last-seen ages for some online and offline peers.
4. `linux/src/main/runtime_events.rs::state_needs_render` excludes the numeric
   RTT field from structural comparison, but originally still compared that
   formatted status string. A change from 40 ms to 41 ms therefore requested
   a complete page rebuild, even on Settings. Relative-age changes take the
   same path without any change in connectivity.
5. `core_worker.rs::drain_core_results` passes that request to
   `shell.rs::render_background_change`. When no editor has focus, `render`
   replaces the page and constructs its text-entry widgets again. This path
   does not require the window to be visible.

This explains a concrete source of unnecessary editable-widget turnover. It
does not establish the laptop's actual turnover rate or account for every
subscription recorded in the incident.

In [GTK 4.14.5 `gtk/gtktext.c`](https://github.com/GNOME/gtk/blob/4.14.5/gtk/gtktext.c),
`gtk_text_init` creates a private `GtkIMMulticontext`; finalization releases it.
Preserving the same `GtkText` objects therefore avoids replacing those private
contexts on this refresh path. This does not assert that every context uses
IBus or that its GTK version matches the laptop's libraries.

The IBus 1.5.33 client source provides a compatible mechanism:
[`client/gtk2/ibusimcontext.c`](https://github.com/ibus/ibus/blob/1.5.33/client/gtk2/ibusimcontext.c)
includes GTK4 support. `ibus_im_context_init` starts input-context creation when
the bus is connected, without requiring focus first. Its finalizer destroys
the proxy and disconnects handlers. This is source evidence, not a measurement
of the laptop's effective GTK input module.

## Targeted fix

Treat the peer's formatted status as a live label, not a structural change.
Update the Devices detail status and trusted Internet route subtitle in place.
Handle empty/non-empty status transitions without replacing editable widgets.

Continue comparing actual permissions, identity, membership, reachability,
transport and configuration fields. Those changes can alter available actions
and must still rebuild their controls. No polling interval, input-method
setting, restart policy or VPN behaviour changes.

## Regression coverage

The Linux regression checks both numeric RTT and the corresponding formatted
status string in synthetic core snapshots. It checks text-widget identity on
Devices, Internet and Settings, including snapshots before window presentation.
It also checks trusted-route fallback text and existing refresh, focus, scroll,
membership and permission behaviour.

These are deterministic widget-lifecycle checks under an isolated display and
session bus. They are not IBus AddMatch/RemoveMatch measurements or NixOS/Wayland
performance results.

Before the fix, the extended structural-comparison test failed on an RTT/status
update. The GTK regression also failed on its first such snapshot because the
Devices controls had been replaced. After the fix, all 25 Linux tests passed
with Rust 1.95.0, GTK 4.14.5 and libadwaita 1.5.0 under Xvfb and a private D-Bus
session. Four Devices snapshots before presentation, three Internet snapshots
and three Settings snapshots retained the same `GtkText` objects. The labels
still updated, and the structural membership/permission checks still passed.

## Laptop follow-up

Confirm the patched IBus daemon is still effective before comparing builds.
Use bounded, metadata-only counts of input-context creation and destruction
for the same views, peer activity and visible/hidden window states. Compare
the installed source with a build containing this fix. Do not record entered
text, clipboard data, configuration contents or D-Bus message bodies.

Further structural changes, paid-market status/age updates and updater events
can still request rebuilds. Their contribution needs separate measurement.
An unchanged snapshot and the already-normalised traffic/last-seen fields do
not, by themselves, request a rebuild. Do not interpret the two-second polling
interval as a measured creation rate.
