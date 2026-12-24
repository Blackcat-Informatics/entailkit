<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit artwork

Write **EntailKit** with a capital E and K. Use lowercase `entailkit` for
the package and the repository. The [logo](entailkit-logo.svg) shows a
black cat holding the arrow from a card of premises to a card with a check
mark. The double turnstile below the arrow is the entailment sign.

Keep the cat and its white glow intact on light and dark backgrounds.
The `service-entailment` group contains the two cards, the arrow and the
turnstile.
See the [source and license notices](../PROVENANCE.md#brand-artwork).

## Sharing card

The [editable card](social-preview.svg) includes the logo so it renders
on its own. When changing the logo, copy the complete `entailkit-logo` group
and its styles and filter into the card. Keep the placement transform
outside the group.

Install DejaVu Sans and the librsvg command-line tools. From the repository
root, rebuild the [PNG](social-preview.png) with this command.

```sh
rsvg-convert -w 1280 -h 640 docs/social-preview.svg -o docs/social-preview.png
```

To publish the card on GitHub, upload the PNG under **Settings → Social preview**.
The [README](../README.md) links directly to the PNG on the current branch.
