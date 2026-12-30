# RISC-V E-Trace format CLI tool

This tool allows inspecting and processing traces in the instruction tracing
format defined in the [Efficient Trace for RISC-V][etrace] specification. It
currently provides subcommands for:

* displaying payloads from a single HART,
* tracing a single HART,
* converting a trace into a CSV,
* gernating a (callgrind) profile from a trace and
* gathering packet statistics.

When built with the `pager` feature, output is displayed via the pager provided
via the `PAGER` environment variable.

> [!NOTE]
> The disassembler used in the `trace` subcommand is known to be incomplete and
> faulty for some instructions.

## Supported formats

Traces are generally read from a trace file containing packets. The tool
supports the following formats (selectable via the `--format` option):

* [Unformatted Trace & Diagnostic Data Packet Encapsulation for RISC-V][encap]
* Siemens Messaging Infrastructure

## Supported trace encoders

The following trace encoders and compatible units are supported (selectable via
the `--unit` option):

* the (original) reference encoder implementation,
* encoders issuing standart support packets and
* the [PULP rv tracer][rv_tracer].

## Configuration/Parameter files

Encoder parameters and potentially other encoder-specific configuration need to
be provided for trace processing. This can be done either via CLI options and a
parameters TOML file or a combined config TOML file.

The paramters TOML format consists of parameters under their specification names
at the root. For example:

    cache_size_p=0
    call_counter_size_p=0
    context_width_p=32
    time_width_p=1
    ecause_width_p=5
    f0s_width_p=0
    iaddress_lsb_p=1
    iaddress_width_p=64
    nocontext_p=0
    notime_p=1
    privilege_width_p=2
    return_stack_size_p=0
    sijump_p=0

> [!NOTE]
> Not all parameters described in the [specification][etrace] are processed.
> Unknown parameters are ignored.

The combined config TOML file with:

* an optional `params` table with the same contents as a paramters file,
* an optional `packet` table with the following (optional) entries:
  * `format` specifying the packet format (e.g. `encap` or `smi`),
  * `hart-id-width` for the format specific width for the hart index/src-id
    field,
  * `ts-width` specifying the format specific width for the packet's timestamp
    field and
  * `trace-type-width` specifying the width for the trace type fields;
* an optional `unit` table with the following (optional) entries:
  * `kind` for specifying the kind of trace unit (effectively the format for
    support payloads, e.g. `reference` or `standard`),
  * `target` for specifying the RISC-V target (mainly used for infering default
    parameters, e.g. `rv32i` or `rv64i`) and
  * `address-mode` for specifying a default or initial address mode (e.g. `full`
    or `delta`).

Values defined in the TOML file can be overriden by corresponding CLI options.
This includes parameters, which can be overriden as a whole by specifying a
parameter TOML file.

## License

This program is licensed under the [Apache License 2.0](./LICENSE).

## Acknowledgment

<img src="./doc/BMFTR_sponsored.jpg" alt="sponsored by BMFTR" height="150" align="left">
<img src="./doc/CHIPS-JU.png" alt="Chips Joint Undertaking" height="75">
<img src="./doc/EU-partnership.png" alt="European Partnership" height="75">

Development of this program was partially funded by the German Federal Ministry
of Research, Technology, and Space (BMFTR) within the ChipsJU project RIGOLETTO
(project number 101194371, grant number 16MEE0547).

[etrace]: <https://github.com/riscv-non-isa/riscv-trace-spec/>
[encap]: <https://github.com/riscv-non-isa/e-trace-encap/>
[rv_tracer]: <https://github.com/pulp-platform/rv_tracer>
