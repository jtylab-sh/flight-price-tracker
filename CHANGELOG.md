# Changelog

## [0.8.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.7.2...v0.8.0) (2027-01-01)


### Features

* **server:** trips say when their price is a hot deal ([#51](https://github.com/jtylab-sh/flight-price-tracker/issues/51)) ([eaa3039](https://github.com/jtylab-sh/flight-price-tracker/commit/eaa30391ba6c138e8f59c311c43060c618cdb989))

## [0.7.2](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.7.1...v0.7.2) (2027-01-01)


### Bug Fixes

* a screen reader hears what happened in Settings and Edit trip, once ([#47](https://github.com/jtylab-sh/flight-price-tracker/issues/47)) ([6647488](https://github.com/jtylab-sh/flight-price-tracker/commit/66474887b89402cfb423339d4e396131a868f688))
* **web:** links that leave the app show an icon, not "(opens in a new tab)" ([#49](https://github.com/jtylab-sh/flight-price-tracker/issues/49)) ([35ad505](https://github.com/jtylab-sh/flight-price-tracker/commit/35ad50567183d486b08f6e0841f1268467914b9c))
* **web:** never leave a person on a blank outline when Back opens a page whose session ended ([#43](https://github.com/jtylab-sh/flight-price-tracker/issues/43)) ([f91fc14](https://github.com/jtylab-sh/flight-price-tracker/commit/f91fc143383fd9a9f7adb7adaa70acbe46cb26ae))


### Performance Improvements

* **web:** load the map's icons only when somebody zooms in ([#48](https://github.com/jtylab-sh/flight-price-tracker/issues/48)) ([25760df](https://github.com/jtylab-sh/flight-price-tracker/commit/25760df21c1029e1142351d2cc671c6e4a8fae2e))
* **web:** start the first page's reads and files from the HTML ([#50](https://github.com/jtylab-sh/flight-price-tracker/issues/50)) ([a36d2cf](https://github.com/jtylab-sh/flight-price-tracker/commit/a36d2cf44d8418e86389acc562149fdfe1180a02))

## [0.7.1](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.7.0...v0.7.1) (2026-12-31)


### Bug Fixes

* a kept page whose words fail to load starts again, and Back after sign-out leads home ([#38](https://github.com/jtylab-sh/flight-price-tracker/issues/38)) ([09d158d](https://github.com/jtylab-sh/flight-price-tracker/commit/09d158d6b91d1907dd8dd219b483ebe131fc0497))
* dialogs say what they ask and scroll, and high contrast shows what is chosen ([#32](https://github.com/jtylab-sh/flight-price-tracker/issues/32)) ([b6e039a](https://github.com/jtylab-sh/flight-price-tracker/commit/b6e039acebe5bd36f7360557940d9df3d3586397))

## [0.7.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.6.0...v0.7.0) (2026-12-29)


### Features

* a content security policy that allows only what the app loads ([#24](https://github.com/jtylab-sh/flight-price-tracker/issues/24)) ([d9035e5](https://github.com/jtylab-sh/flight-price-tracker/commit/d9035e50f6e8e603e446cac94423f8ff2a3d28d9))
* API keys in Settings ([#26](https://github.com/jtylab-sh/flight-price-tracker/issues/26)) ([0ecab87](https://github.com/jtylab-sh/flight-price-tracker/commit/0ecab8738055971c34c34cbc5c7d3f4663ce6d47))
* describe a trip in your own words and get the form filled in ([#23](https://github.com/jtylab-sh/flight-price-tracker/issues/23)) ([4d3d96f](https://github.com/jtylab-sh/flight-price-tracker/commit/4d3d96fcc78591119e0ead718e6f19021c8ecbeb))
* read a described trip into a draft (server half) ([#13](https://github.com/jtylab-sh/flight-price-tracker/issues/13)) ([24b6281](https://github.com/jtylab-sh/flight-price-tracker/commit/24b628137ca2d4e25b67c4b7623a08a5c8d5ac0e))


### Bug Fixes

* a call to a price source is not lost on a connection it just closed ([#1](https://github.com/jtylab-sh/flight-price-tracker/issues/1)) ([e7e5722](https://github.com/jtylab-sh/flight-price-tracker/commit/e7e57225d5dd1daebc7ab41ab783eb71e9d9be8a))
* a loading or restored page waits for the server to say whose it is ([#29](https://github.com/jtylab-sh/flight-price-tracker/issues/29)) ([5d50ada](https://github.com/jtylab-sh/flight-price-tracker/commit/5d50adaa7557d1ac70e622768ebd510e5e1c5c53))
* a save changes only what the person changed, and says what it did ([#10](https://github.com/jtylab-sh/flight-price-tracker/issues/10)) ([8c2a2d2](https://github.com/jtylab-sh/flight-price-tracker/commit/8c2a2d230907d3cf0517cfebd0f954911ac6605a))
* check a source's prices, links and texts before they are used ([#22](https://github.com/jtylab-sh/flight-price-tracker/issues/22)) ([4356e09](https://github.com/jtylab-sh/flight-price-tracker/commit/4356e09dfd4dda73610b96ed2d521bf4eadb226a))
* every paid search that was sent counts against the monthly cap ([#12](https://github.com/jtylab-sh/flight-price-tracker/issues/12)) ([f9870f5](https://github.com/jtylab-sh/flight-price-tracker/commit/f9870f5ddd4f337cd8fe731321d98c93889c5eb9))
* every tab knows who is signed in, and nobody sees the last person's trips ([#15](https://github.com/jtylab-sh/flight-price-tracker/issues/15)) ([7005483](https://github.com/jtylab-sh/flight-price-tracker/commit/700548397342033e1d0c3305a32603f24906aba0))
* Explore keeps typed text, and a used invite says so when revoked ([#2](https://github.com/jtylab-sh/flight-price-tracker/issues/2)) ([57e849a](https://github.com/jtylab-sh/flight-price-tracker/commit/57e849a7ede85bcdf9af3456564a36f5ac4da47c))
* Explore retries a lost call once, and a paid search is never repeated ([#9](https://github.com/jtylab-sh/flight-price-tracker/issues/9)) ([51d673c](https://github.com/jtylab-sh/flight-price-tracker/commit/51d673cfb54ea89f3334786f60980a6e0116171e))
* one server per database, setup code always shown, fair sign-in waits ([#6](https://github.com/jtylab-sh/flight-price-tracker/issues/6)) ([4b0eb1c](https://github.com/jtylab-sh/flight-price-tracker/commit/4b0eb1cb3a8403b2d26699895b05b0ac9531f974))
* slow addresses and failing sources no longer hold up the checks ([3b9910b](https://github.com/jtylab-sh/flight-price-tracker/commit/3b9910b7285c649e15e023c26518c4400a5c4edf))
* slow and oversized requests hold up the server less ([#21](https://github.com/jtylab-sh/flight-price-tracker/issues/21)) ([2ce8ad5](https://github.com/jtylab-sh/flight-price-tracker/commit/2ce8ad5a6e0f74fbf9ed988f225decb00e39c8a1))
* small things in the web app that got in the way ([#11](https://github.com/jtylab-sh/flight-price-tracker/issues/11)) ([dc6598f](https://github.com/jtylab-sh/flight-price-tracker/commit/dc6598fae6570f3adf1572ebf71b5d818ce4384c))


### Performance Improvements

* smaller first load, trip form and Settings ([#5](https://github.com/jtylab-sh/flight-price-tracker/issues/5)) ([dd7563c](https://github.com/jtylab-sh/flight-price-tracker/commit/dd7563c78811f73053c5c0d350a200dc9cf9249f))
* trips show sooner, and an open tab survives a release ([#8](https://github.com/jtylab-sh/flight-price-tracker/issues/8)) ([382f9a6](https://github.com/jtylab-sh/flight-price-tracker/commit/382f9a6e937ed5a0e1424928da6b508756ad1f00))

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
