# Implemented native SDK contracts

This reference describes actual code on the native-sdk branch, not the wider
proposal in api-specification.md. Native application callsites have been
wired but require full application compilation and UI verification.

## Context commands and native surfaces

Use Plugin::menu_commands and Plugin::run_menu_command to contribute actions
for MenuTarget::Channel, Guild or Message. Declare the corresponding
capability; the user must grant it. CommandToken is generated only by the
manager, and revalidated against the exact target, account and activation
when clicked. The legacy user menu contract remains available separately.

Plugin::surface_items provides generic host-rendered labels and command
buttons for Surface::ComposerFooter and Surface::MemberListHeader.
Declare HookMask::SURFACE. The host supplies an authorized StoreView.
Labels are plain bounded text and tone; a button references a declared
menu command owned by that same plugin, not a direct callback. Duplicate
IDs, invalid contributions, ungranted actions and stale targets are rejected.
The host names widgets by plugin and local ID and invokes a command only
on a native click.

Desktop actions currently include bounded clipboard text, validated HTTPS
browser links and local notification toasts. No arbitrary process launch,
file path, raw network request or credential access is exposed by these
interfaces. Native built-ins are trusted Rust, not a sandbox.

## Authorized queries

StoreView::collection accepts query::Collection and query::PageRequest.
Available collections: guilds, channels in a guild or DMs, loaded messages
in a channel, known members in the currently visible guild context, roles,
and relationships. It returns an optional IdPage, sorted in ascending
snowflake ID order, with an exclusive continuation cursor. The maximum
page size is 100. A cursor does not promise a stable snapshot. The host
filters hidden/private/unknown channels and stale/deleted/pending message
data and never performs network requests for a query. Retrieve individual
records through the existing StoreView getters.

## Other implemented interfaces

- Plugin metadata, settings schemas, indexed built-in registry, dependency
  validation, account lifecycle, hook masks and panic cleanup.
- EventMask and EventContext, typed store getters, bounded task and timer
  scheduling, activation-scoped results, atomic account storage batches.
- Transactional message hooks; typed UI policies, header/composer
  contributions and image tooltip providers.
- Plugin manager search, status filters, setting reset, dependency display,
  capability grants and diagnostics.

## Remaining implementation and validation

The SDK is not complete against the full original specification. More
native surface types, user/voice/profile and other context targets,
general command arguments and shortcut dispatch, broader host event and
store fields, settings lifecycle callbacks and additional reviewed desktop
services are still outstanding. The full application build, native
interaction tests and cross-platform CI have not yet been run. Local
library and isolated Store adapter tests are not a substitute for these
gates. Catalog porting is separate and has not been expanded in these
shared API commits.
