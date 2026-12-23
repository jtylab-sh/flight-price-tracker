# Changelog

## [0.6.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.5.0...v0.6.0) (2026-12-23)


### Features

* accounts with invites and passkeys on the server ([#43](https://github.com/jtylab-sh/flight-price-tracker/issues/43)) ([743ba3b](https://github.com/jtylab-sh/flight-price-tracker/commit/743ba3be120ec8b7a1bc392e0520583745a2e06d))
* accounts, invites and passkeys on the screens ([#45](https://github.com/jtylab-sh/flight-price-tracker/issues/45)) ([fda8673](https://github.com/jtylab-sh/flight-price-tracker/commit/fda86739644392883d2e1a8810c6d9bf252e7636))
* API keys and an MCP server ([#47](https://github.com/jtylab-sh/flight-price-tracker/issues/47)) ([c3696eb](https://github.com/jtylab-sh/flight-price-tracker/commit/c3696ebe480434b6f58bfa247c1972f6d99645f5))


### Bug Fixes

* airport search crashed Add trip at the second typed letter ([#46](https://github.com/jtylab-sh/flight-price-tracker/issues/46)) ([e71b252](https://github.com/jtylab-sh/flight-price-tracker/commit/e71b252b2eedb88f3fa0fb5374758c67144d7acc))
* trips, checks and accounts stay right when things happen at once ([#48](https://github.com/jtylab-sh/flight-price-tracker/issues/48)) ([39ae484](https://github.com/jtylab-sh/flight-price-tracker/commit/39ae484a2e760f7042c3f668c078f5dd60ea1a2e))

## [0.5.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.4.0...v0.5.0) (2026-12-22)


### Features

* one-way trips and open jaws on the screens ([#42](https://github.com/jtylab-sh/flight-price-tracker/issues/42)) ([b91fb1d](https://github.com/jtylab-sh/flight-price-tracker/commit/b91fb1da33290ed794420e4b76939d9053f08909))
* one-way trips and open jaws on the server ([#37](https://github.com/jtylab-sh/flight-price-tracker/issues/37)) ([0ab7301](https://github.com/jtylab-sh/flight-price-tracker/commit/0ab7301c62be6fbb5159484c09ac01df9fa98759))

## [0.4.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.3.0...v0.4.0) (2026-12-22)


### ⚠ BREAKING CHANGES

* databases from 0.3.0 or older must be deleted and seeded again (one schema, scripts/seed.ts) ([#32](https://github.com/jtylab-sh/flight-price-tracker/issues/32))

### Features

* databases from 0.3.0 or older must be deleted and seeded again (one schema, scripts/seed.ts) ([#32](https://github.com/jtylab-sh/flight-price-tracker/issues/32)) ([51fc900](https://github.com/jtylab-sh/flight-price-tracker/commit/51fc9001dbcc09eec0954e1943365994b0fbe93a))
* explore API, the cheapest round trip per destination from your airports in a month ([#35](https://github.com/jtylab-sh/flight-price-tracker/issues/35)) ([bcf7743](https://github.com/jtylab-sh/flight-price-tracker/commit/bcf774327d135e7a0d6c7a7b9b87bee97052b79d))
* Explore, the cheapest destinations from your airports ranked and priced on the globe, one click from a trip ([#36](https://github.com/jtylab-sh/flight-price-tracker/issues/36)) ([97fb609](https://github.com/jtylab-sh/flight-price-tracker/commit/97fb609090399c85b7c93eb5236a367974040f67))
* trips as arcs on a MapLibre globe beside the list ([#34](https://github.com/jtylab-sh/flight-price-tracker/issues/34)) ([a19d67e](https://github.com/jtylab-sh/flight-price-tracker/commit/a19d67ed71950323c8bf2d18d8613c2f89e21155))

## [0.3.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.2.0...v0.3.0) (2026-12-22)


### Features

* leave out airlines on official safety lists ([#30](https://github.com/jtylab-sh/flight-price-tracker/issues/30)) ([ceca1eb](https://github.com/jtylab-sh/flight-price-tracker/commit/ceca1eb83cd44a35e661bdcfaacacd77a347f891))
* trip filters and an airline block list (server) ([#24](https://github.com/jtylab-sh/flight-price-tracker/issues/24)) ([9d3a234](https://github.com/jtylab-sh/flight-price-tracker/commit/9d3a234387a118992abb9eb68bd95453115dbe83))
* trip filters and the airline block list in the app ([#26](https://github.com/jtylab-sh/flight-price-tracker/issues/26)) ([9eb331d](https://github.com/jtylab-sh/flight-price-tracker/commit/9eb331d06b6b921bf3068234bed930e14e0ae4bd))
* weekly summary of your trips and notification choices per trip ([#28](https://github.com/jtylab-sh/flight-price-tracker/issues/28)) ([7a41442](https://github.com/jtylab-sh/flight-price-tracker/commit/7a4144299c2ddfff6699f89b3d2f6e070b403a65))

## [0.2.0](https://github.com/jtylab-sh/flight-price-tracker/compare/v0.1.0...v0.2.0) (2026-12-22)


### Features

* airline names instead of codes ([#16](https://github.com/jtylab-sh/flight-price-tracker/issues/16)) ([6c3ee1d](https://github.com/jtylab-sh/flight-price-tracker/commit/6c3ee1d17369583429251e7816e57b6d570d6f46))
* price sources in the trip page, the form and Settings ([#19](https://github.com/jtylab-sh/flight-price-tracker/issues/19)) ([f1acaba](https://github.com/jtylab-sh/flight-price-tracker/commit/f1acabad760e9d4fbcbcd0472a7944a1df51e735))
* Ryanair and SerpApi price sources with caps and fallback ([#17](https://github.com/jtylab-sh/flight-price-tracker/issues/17)) ([fbf38c8](https://github.com/jtylab-sh/flight-price-tracker/commit/fbf38c8ccdf66bcd3c42f59bd35b25aff6e69c54))

## 0.1.0 (2026-12-22)


### Features

* airport data, search and nearest airports ([#4](https://github.com/jtylab-sh/flight-price-tracker/issues/4)) ([174f960](https://github.com/jtylab-sh/flight-price-tracker/commit/174f960181d21a580228f368260affb35ae6dda7))
* container image, compose file, releases and docs ([#3](https://github.com/jtylab-sh/flight-price-tracker/issues/3)) ([5183f6b](https://github.com/jtylab-sh/flight-price-tracker/commit/5183f6beb921b74e6ce49368261d2e795a4cdf4e))
* new-low alerts through Apprise ([#12](https://github.com/jtylab-sh/flight-price-tracker/issues/12)) ([61a001f](https://github.com/jtylab-sh/flight-price-tracker/commit/61a001fe7b468c6accfccc1bf87b25c56d6408c6))
* **server:** scaffold with config, logging, health and static serving ([#1](https://github.com/jtylab-sh/flight-price-tracker/issues/1)) ([0682eb6](https://github.com/jtylab-sh/flight-price-tracker/commit/0682eb67f5eb3f7dbfc184234fd548b45fd12138))
* sign-in with first-run admin setup ([#5](https://github.com/jtylab-sh/flight-price-tracker/issues/5)) ([4a3716d](https://github.com/jtylab-sh/flight-price-tracker/commit/4a3716dd4ca8dbaf03a16788f7818b820489b2f2))
* trips screens (list, add, detail) ([#11](https://github.com/jtylab-sh/flight-price-tracker/issues/11)) ([a53e2b7](https://github.com/jtylab-sh/flight-price-tracker/commit/a53e2b778d1b1bf7171face2f6f4fb8be6c794b1))
* trips, Travelpayouts price source and the price checker ([#10](https://github.com/jtylab-sh/flight-price-tracker/issues/10)) ([d90bb00](https://github.com/jtylab-sh/flight-price-tracker/commit/d90bb00c53e267604f72694e1407bb6cfe377c1b))
* **web:** scaffold with shell, theme, i18n and design tokens ([#2](https://github.com/jtylab-sh/flight-price-tracker/issues/2)) ([0f8bf44](https://github.com/jtylab-sh/flight-price-tracker/commit/0f8bf445bdd3f817ab422e96fbd3ed7b02495a37))


### Bug Fixes

* alerts link to the trip instead of a long booking link ([#13](https://github.com/jtylab-sh/flight-price-tracker/issues/13)) ([5fba9d3](https://github.com/jtylab-sh/flight-price-tracker/commit/5fba9d3d1d20db38ffd6547bbda4765edbd5ca88))
