# Governance

## Kinds of connector

| Kind | Maintained by | Listed in ODIN |
|---|---|---|
| Official | the ODIN team | yes |
| Vendor-official | the provider's team, with an ODIN maintainer as reviewer | after ODIN's review |
| Community | its author | after ODIN's review |

## Maintainers

The ODIN team maintains this repository. Every change needs a maintainer's approval; a connector also needs a code owner of its
folder (see `CODEOWNERS`).

## Releases

`develop` to `staging` to `main`, on the maintainers' decision. Each connector carries its own version in its manifest.

## Listing in ODIN

A connector here is not listed in ODIN until it passes ODIN's plugin review (automatic checks, then a human review of its scopes,
its data handling and its approvals). A listed connector can be suspended.
