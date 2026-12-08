# Mutation testing

`scripts/mutants.ps1` runs [cargo-mutants](https://mutants.rs) (v27) on the code whose mistakes hurt
most. cargo-mutants changes one thing at a time (a `<` into `<=`, an `&&` into `||`, a function body
into `true` or `Default::default()`), builds a copy of the repository and runs the tests. A change
that no test notices is "missed": code that no test really checks. Every missed mutant below either
got a new test or has a one-line reason why no test can tell it apart (an "equivalent" mutant).

| Run | Scope | Tests used |
|---|---|---|
| core | `crates/core`: `admin.rs` (the settings-code `Gate` and the code hash), `config.rs`, `apps.rs` (config, app and rows files), `catalog.rs` (the app library), `theme/code.rs` (TVL1), `theme/share.rs` (TVL2), `buttons.rs` (the button map; the display names are left out) | the crate's unit tests |
| focus | `launcher/slint`: `core/focus.rs`, `core/navigation.rs` and the marker parsers of `core/walk.rs` | the crate's unit tests |
| gate | `launcher/slint/src/screens/mod.rs`: `Shared::gate`, `Ctx::needs_code`, `open_guarded`, `code_is_right`, `open_tile` | `tests/settings_code.rs` |

```
powershell -File scripts\mutants.ps1                    # all three runs, two builds at a time
powershell -File scripts\mutants.ps1 -Runs core -Jobs 1  # one run, one build at a time (the Wyse, or a busy PC)
powershell -File scripts\mutants.ps1 -Runs core -Iterate # only what was missed last time
```

The results go to `mutants-results` in the temp folder (`-Out` to change it): `summary.txt` with the
counts and every missed mutant, and cargo-mutants' own `mutants.out` folders. It is a heavy job: run
nothing else heavy at the same time. On the Wyse, run it with `-Jobs 1` only if the flash drive has
room for a copy of the repository and its build; a build PC is the better place.

## Results on the build laptop (8 December 2026)

**core** (622 mutants, two jobs, 34 minutes): 423 caught, 133 missed, 53 unviable (they do not
build), 13 timeouts (counted as caught: see the reasons). For every missed mutant a test was added
(first table) or a reason written (second table). The re-run of the missed ones (`-Iterate`) was
started and stopped by the session's memory guard before it finished, so the new tests are checked
by `cargo test` only: they pass, and each was written against its mutant's exact change. Re-run
`-Runs core -Iterate` to confirm the count of missed mutants left (expected: the reasons below).

**focus** and **gate** (146 and 13 mutants): the unmutated baseline built and passed (120 s build,
1 s tests), 5 mutants were tested (5 caught), and then the run was stopped by the session's memory
guard: each mutant rebuilds the Slint crate, two at a time. These runs are still to do, with
`-Jobs 1`, on a build PC with nothing else running (about two hours). The focus walk's unit tests
were extended beforehand (`core/navigation.rs`: edges, ties and sideways weighting; `core/focus.rs`:
the wheel gap, change reports, OK on an item off screen, per-screen Back handlers, the pointer flag).

## Missed mutants: tests added

Each line is a group of missed mutants and the test that now catches them.

| Where | Mutants | Test |
|---|---|---|
| `apps.rs` `is_false` | the `keepOpen`/`startHidden` flags written when off, or never | `keep_open_and_start_hidden_are_written_only_when_on` |
| `apps.rs` `AppEntry::validate`, `RowsFile::validate` | `>` into `>=`, `==` or `<` on the name and title limits and the schema number | `name_and_title_limits_are_exact_and_newer_schemas_are_refused` |
| `buttons.rs` `default_keys`, `ui_reads_key`, `InputMap::raw`, `ui_does`, `action_of` | the digit keys, the keys the UI reads itself, the pad-slot guard, the keyboard-only meanings | `digits_ui_keys_slots_and_devices_are_exact` |
| `buttons.rs` `ButtonError` `Display` | an empty message | `button_errors_say_what_is_wrong` |
| `buttons.rs` `buttons`, `buttons_for`, `sort_key` | empty lists, a lost device filter, every constant sort key | `button_lists_are_complete_and_in_order` |
| `buttons.rs` `fixed_meaning` | the fixed keyboard meanings applied to the pad, or lost | `fixed_meanings_belong_to_their_device` |
| `buttons.rs` `InputFile::problems` | a newer file not reported | `a_newer_input_file_is_a_problem` |
| `buttons.rs` `InputFile::assign` | other devices' and other slots' entries dropped, the HID arm lost | `assigning_keeps_the_other_entries` |
| `catalog.rs` `Catalog::validate` | `>` into `>=`, `==` or `<` on the limits | `catalog_limits_are_exact` |
| `catalog.rs` `Catalog::find` | `None`, `!=` | `entries_are_found_by_id` |
| `catalog.rs` `resources_file` | an empty path | `the_resources_list_is_found_and_used` |
| `catalog.rs` `unique_id`, `normalise_url`, `name_from_url` | the id-length arithmetic, `||`/`&&` swaps | `ids_and_addresses_at_their_edges` |
| `catalog.rs` `expand_vars` | the variable-name guard | more cases in `variables_expand` |
| `config.rs` `shell_option_id_ok`, `clean_shell_options` | bad option ids kept, good ones dropped | `shell_options_keep_only_good_ids` |
| `config.rs` `ConfigPaths` getters, `from_env`, `read_json`, `load_apps` | every file path empty, the env override lost, any read error taken for "no file yet" | `every_file_has_its_own_name_and_errors_are_not_missing_files` |
| `theme/code.rs` `decode` | the pasted-text limit (`*` into `+` or `/`, `>` into `>=`), the code and JSON limits, the eight-digit checksum | more cases in `too_long` |
| `theme/code.rs` `split_version` | more than six digits, a version not followed by a dash | more cases in `not_a_code` |
| `theme/code.rs` `check_pack_hint` | `&&` into `||` (a path accepted as a pack name) | `pack_hints_are_plain_file_names` |
| `theme/code.rs` `plain_error`, `plain_serde` | an empty or invented message | `serde_messages_lose_their_line_numbers` |
| `theme/share.rs` `my_colours_name` | an invented name | `my_colours_names_fit_the_name_limit` |
| `theme/share.rs` `read_code`, `read_v2` | the pasted-text, code and JSON limits | `length_limits_are_exact` |
| `theme/share.rs` `base32_decode` | left-over bits accepted (`&&` into `||`, `<` into `<=`) | `base32_refuses_left_over_bits` |
| `theme/share.rs` `same_fields` | always `true`, the object/value arm lost, `&&` into `||` | `same_fields_compares_keys_at_every_level` |
| `theme/share.rs` `no_such_shell` | control characters kept instead of dropped | `an_unknown_shell_is_named_without_control_characters` |


## Missed mutants: reasons (equivalent or unreachable)

| Mutant | Reason |
|---|---|
| `buttons.rs` `KeyBinding::mods`, `default_keys`: `\|` into `^` | the modifier bits are distinct, so `^` and `\|` give the same number |
| `catalog.rs` `resources_file` into `None` | the repository's `resources/catalog.json` is the built-in list, so a test cannot tell the file from the fallback |
| `theme/code.rs` `encode`: `>` into `==`/`>=` on the JSON and code limits | a skin that passes `validate_skin` is far below both limits; the decoder's limits are tested |
| `theme/code.rs` `strip_prefix`: guard `v > CODE_VERSION` into `true`, `>` into `>=` | `split_version` refuses version 0, and version 1 is matched by the arm before |
| `theme/code.rs` `split_version`: the first `\|\|` into `&&` | with no digits, `"".parse()` fails and gives the same `NotACode` |
| `theme/share.rs` `encode_look`: `>` into `==`/`>=` on the JSON and code limits | as for TVL1: a valid look is far below both limits |
| `theme/share.rs` `encode_look`: `compressed.len() < json.len()` into `<=` | at equal length either form is written and both read back the same |
| `theme/share.rs` `read_v2`: `bytes.len() < 6` into `<=` | six bytes leave one byte of JSON, never an object, so the code is `Damaged` either way |
| `theme/share.rs` `base32_encode`, `base32_decode`: `\|` into `^` | the buffer is shifted left first, so its low bits are zero and `^` equals `\|` |
| the 13 timeouts (`config.rs` `snap_text_scale`, `step_text_scale`; `catalog.rs` `unique_id`, `expand_vars`, `split_args`) | the mutant makes a loop endless; the tests that use it never end, so cargo-mutants stops them: these count as caught |
