# Changelog

All notable changes to this project will be documented in this file. Its format
is based on https://keepachangelog.com/en/1.1.0/.

## 0.3.1 - 2026-12-30

### Fixed

- The `csv` subcommand did spawn a pager if the CSV was written to a file
  instead of stdout.
- When closing a pager or stdout for multi-threaded commands, we would report
  spurious errors.

## 0.3.0 - 2026-12-28

### Added

- CLI option `-c`/`--config` for specifying a TOML file carrying some
  confiuration that could previously only be specified via individual CLI
  options.
- CLI options `-j`/`--jobs` and `--queue-limit` controlling some aspects of how
  work is parallelized in the `csv` and `prof` subcommands.
- `payloads` subcommand specific CLI option `--show-pkt-time` for displaying
  timestamps from packet headers.
- `trace` subcommand specific CLI options `--show-sync-time` and
  `--show-pkt-time` for displaying timestamps from sync payloads and packet
  headers, respectively.

### Changed

- A pager is now only spawned for subcommands that do potentially generate a lot
  of output, not unconditionally for any subcommand.
- Traces are processed using a (configurable) fixed number of threads in the
  `csv` and `prof` subcommands. Traces from a single source are now processed in
  multiple threads if possible.
- The `cli-table` dependency was upgraded to version `0.6`.
- The `either` dependency was upgraded to version `1.19`.
- The `riscv-etrace` dependency was upgraded to version `0.11`.
- The `toml` dependency was upgraded to version `1.2`.

### Fixed

- The prof subcommand now determines the output path from the trace file's path
  in absence of the optional `--profile` CLI option. Previously, we would error
  out if no path was specified.

## 0.2.0 - 2026-06-06

### Added

- `prof` subcommand for generating a profile in the callgrind format from a
  trace file.
- `--address-mode` CLI option for selecting a default address mode, meant for
  trace unit that do not communicate this setting via a support payload.

### Changed

- The `clap` dependency was upgraded to version `4.6`.
- The `riscv-etrace` dependency was upgraded to version `0.10`.
- The `either` dependency was upgraded to version `1.16`.

### Fixed

- Instructions following a return from exception or interrupt are no longer
  obscurred. This happened when the return was not coinciding with a privilege
  (mode) change.

## 0.1.0 - 2026-03-19

### Added

- Initial version of the `rvet` command line utility, featuring subcommands for
  displaying payloads, tracing, conversion to CSV and gathering packet
  statistics.
