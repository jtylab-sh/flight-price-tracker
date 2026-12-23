# Changelog

## [0.6.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.5.0...v0.6.0) (2026-12-23)


### Features

* accounts with invites and passkeys on the server ([cef8b61](https://github.com/jtylab-sh/flight-price-tracker/commit/cef8b6163b7869f83c1bee4050f39f23110efc3c))
* accounts, invites and passkeys on the screens ([312dd9f](https://github.com/jtylab-sh/flight-price-tracker/commit/312dd9f069a5b698306538aecc1e607f3e7fa270))
* API keys and an MCP server ([35b2af8](https://github.com/jtylab-sh/flight-price-tracker/commit/35b2af8d529d49a4c2c2801e736ae015ae6f617a))


### Bug Fixes

* airport search crashed Add trip at the second typed letter ([bbfe175](https://github.com/jtylab-sh/flight-price-tracker/commit/bbfe1757abf854376d4bef01cc52d2547a32e5b2))
* trips, checks and accounts stay right when things happen at once ([1eed1a3](https://github.com/jtylab-sh/flight-price-tracker/commit/1eed1a3c9b2d3d894209e3724cf1d41fa4573a37))

## [0.5.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.4.0...v0.5.0) (2026-12-22)


### Features

* one-way trips and open jaws on the screens ([8cae84a](https://github.com/jtylab-sh/flight-price-tracker/commit/8cae84a597a5395ee70f21a00f39df3f143b741c))
* one-way trips and open jaws on the server ([d913f9c](https://github.com/jtylab-sh/flight-price-tracker/commit/d913f9c2d04285b64470ef47a6dc445eca351f69))

## [0.4.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.3.0...v0.4.0) (2026-12-22)


### ⚠ BREAKING CHANGES

* databases from 0.3.0 or older must be deleted and seeded again (one schema, scripts/seed.ts)

### Features

* databases from 0.3.0 or older must be deleted and seeded again (one schema, scripts/seed.ts) ([a47bcc9](https://github.com/jtylab-sh/flight-price-tracker/commit/a47bcc9edf93e5ee9c6ea38b3032d2a89b085c31))
* explore API, the cheapest round trip per destination from your airports in a month ([2b1f3c1](https://github.com/jtylab-sh/flight-price-tracker/commit/2b1f3c166330424619a17af05506e8c0a6e160d5))
* Explore, the cheapest destinations from your airports ranked and priced on the globe, one click from a trip ([e8ef43a](https://github.com/jtylab-sh/flight-price-tracker/commit/e8ef43a6b382726a3c76100744566b598c3a1bec))
* trips as arcs on a MapLibre globe beside the list ([35cae5a](https://github.com/jtylab-sh/flight-price-tracker/commit/35cae5a3cd2c6384f0fbfa72ff4646c2bdac5fa4))

## [0.3.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.2.0...v0.3.0) (2026-12-22)


### Features

* leave out airlines on official safety lists ([1e9f8b1](https://github.com/jtylab-sh/flight-price-tracker/commit/1e9f8b146b43df676409443d98eebfbffecbea0e))
* trip filters and an airline block list (server) ([4e86f0d](https://github.com/jtylab-sh/flight-price-tracker/commit/4e86f0d1587bbb1a3f0f02fe34ef13ffa515c6a4))
* trip filters and the airline block list in the app ([2d05d65](https://github.com/jtylab-sh/flight-price-tracker/commit/2d05d65c16683bc62fce7a0f63c57491464dffa1))
* weekly summary of your trips and notification choices per trip ([0c62212](https://github.com/jtylab-sh/flight-price-tracker/commit/0c6221295e1be5774e821b16b79769daf7616569))

## [0.2.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.1.0...v0.2.0) (2026-12-22)


### Features

* airline names instead of codes ([3712a59](https://github.com/jtylab-sh/flight-price-tracker/commit/3712a5924768b66c9ac355654876160b571f34c1))
* price sources in the trip page, the form and Settings ([2ac326c](https://github.com/jtylab-sh/flight-price-tracker/commit/2ac326cf375ae225f3cbe5a0fd4a157647938394))
* Ryanair and SerpApi price sources with caps and fallback ([27ed9e3](https://github.com/jtylab-sh/flight-price-tracker/commit/27ed9e36e9f4ee062547d1966e03d0e8fcdb7021))

## 0.1.0 (2026-12-22)


### Features

* airport data, search and nearest airports ([ac0e325](https://github.com/jtylab-sh/flight-price-tracker/commit/ac0e325d6ac86f842daf8565c12ab5d6db48a6d6))
* container image, compose file, releases and docs ([6f3afe1](https://github.com/jtylab-sh/flight-price-tracker/commit/6f3afe1f771dad02fb9b3791837bb08187955b3f))
* new-low alerts through Apprise ([59021c8](https://github.com/jtylab-sh/flight-price-tracker/commit/59021c8f2922a855505fcb9e5b39844aa55977ce))
* **server:** scaffold with config, logging, health and static serving ([ba6129a](https://github.com/jtylab-sh/flight-price-tracker/commit/ba6129a44a9ef3d31f62cce93e45880ced21039b))
* sign-in with first-run admin setup ([3436032](https://github.com/jtylab-sh/flight-price-tracker/commit/34360326e3f0926f473f752b404fe6c849dd86e5))
* trips screens (list, add, detail) ([4af0667](https://github.com/jtylab-sh/flight-price-tracker/commit/4af066730533dcf39bccb4263d25f823cb9ad48f))
* trips, Travelpayouts price source and the price checker ([9485818](https://github.com/jtylab-sh/flight-price-tracker/commit/948581817d138e4c407cb5f9597a47c5570bd527))
* **web:** scaffold with shell, theme, i18n and design tokens ([4620ff2](https://github.com/jtylab-sh/flight-price-tracker/commit/4620ff26480480152dd5d5eeefb0fe2d61b683a3))


### Bug Fixes

* alerts link to the trip instead of a long booking link ([5b3a5f4](https://github.com/jtylab-sh/flight-price-tracker/commit/5b3a5f4b723f49e645b66cad9228247bbe43b601))
