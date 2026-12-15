// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0

mod binary;
mod conf;
mod csv;
mod pretty;
mod profile;
mod reader;
mod reducer;
mod stack;
mod stat;
mod symbols;
mod util;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, hash_map};
use std::io::{Write, stdout};
use std::num::NonZeroU8;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use cli_table::{Cell, Table};
use riscv_etrace::{instruction, packet, tracer, types};

use instruction::decode::MakeDecode;
use instruction::info::Info;
use reader::PayloadReceiver;
use symbols::Provider;

fn main() -> anyhow::Result<()> {
    use conf::commands::Command;

    let args: conf::Cli = clap::Parser::parse();

    #[cfg(feature = "pager")]
    if args.pager {
        pager::Pager::new().setup();
    }

    let params = args
        .params
        .map(|path| {
            let toml_str = std::fs::read_to_string(path).context("Could not load parameters")?;
            toml::from_str(toml_str.as_ref()).context("Could not parse parameters")
        })
        .transpose()?
        .unwrap_or_else(|| {
            use conf::unit::Target;

            let mut res = riscv_etrace::config::Parameters::default();
            match args.unit.target {
                Some(Target::Rv32I) => res.iaddress_width_p = NonZeroU8::new(32).unwrap(),
                Some(Target::Rv64I) => res.iaddress_width_p = NonZeroU8::new(64).unwrap(),
                None => {}
            }
            res
        });

    let target: riscv_isa::Target = args
        .unit
        .target
        .map(Into::into)
        .or_else(|| MakeDecode::infer_from_params(&params))
        .unwrap_or_else(MakeDecode::rv32i_full);

    let decoder = packet::builder()
        .with_params(&params)
        .with_hart_index_width(args.packet.hart_id_width)
        .with_timestamp_width(args.packet.ts_width)
        .with_trace_type_width(args.packet.trace_type_width)
        .for_unit(args.unit.kind.into());
    let tracer = tracer::builder()
        .with_address_mode(args.unit.address_mode.into())
        .with_params(&params);

    let res = match args.command {
        Command::Payloads {
            filter,
            src_id,
            trace,
        } => {
            let mut out = stdout().lock();
            let handler = reader::SingleHart::new(filter, src_id);
            reader::Reader::new(trace.as_ref(), decoder, args.packet.format)?
                .with_handler(handler)
                .try_for_each(|p| writeln!(out, "{}", p?).map_err(Into::into))
        }
        Command::Trace {
            filter,
            src_id,
            show_payloads,
            trace,
            program,
        } => {
            let handler = reader::SingleHart::new(filter, src_id);
            let mut reader = reader::Reader::new(trace.as_ref(), decoder, args.packet.format)?
                .with_handler(handler);
            let mut tracer = tracer
                .with_binary(program.build(target)?)
                .build::<riscv_etrace::types::stack::NoStack, _>()
                .context("Could not set up tracer")?;

            let mut printer = pretty::Printer::new(stdout().lock(), &params);
            let mut stacks: HashMap<types::Context, Rc<RefCell<stack::State>>> = Default::default();
            let mut current_stack: Option<Rc<RefCell<stack::State>>> = None;
            reader.try_for_each(|p| {
                let payload = p?;
                printer.report(show_payloads.then_some(&payload), false)?;
                let res = tracer
                    .process_payload(&payload)
                    .context("Could not process payload");
                if let Err(err) = res {
                    printer.report(err.chain(), true)?;
                    return tracer.is_recovering().then_some(()).ok_or(err);
                }

                let res = process_items(&mut tracer, |i, b| {
                    let pc = i.pc();
                    match i.kind() {
                        tracer::item::Kind::Regular(insn) => {
                            let stack = current_stack.clone().unwrap_or_default();
                            let mut stack = stack.borrow_mut();

                            let syms = b.get_symbols(pc).filter(|s| s.is_code());
                            let at_fn_entry = stack.at_fn_entry();
                            if let Err(err) = stack.process_item(pc, insn) {
                                if !matches!(err, stack::Error::NoFrame) {
                                    printer.report(std::iter::once(err), false)?;
                                }
                                *stack = stack::State::new(pc);
                            }
                            if insn.is_return_from_trap() {
                                *stack = stack::State::new(pc);
                                current_stack = None;
                            }
                            let depth = stack.stack().depth();
                            printer.process_insn(pc, insn, depth, at_fn_entry, syms)
                        }
                        tracer::item::Kind::Trap(info) => printer.process_trap(pc, info),
                        tracer::item::Kind::Context(ctx) => {
                            current_stack = Some(stacks.entry(*ctx).or_default().clone());
                            printer.process_ctx(ctx)
                        }
                    }
                });
                if let Err(err) = res {
                    printer.report(err.chain(), true)?;
                    return tracer.is_recovering().then_some(()).ok_or(err);
                }

                let status = tracer
                    .qual_status()
                    .filter(|s| *s != packet::sync::QualStatus::NoChange);
                printer.report(status, true).map_err(Into::into)
            })
        }
        Command::Csv {
            filter,
            src_id,
            trace,
            program,
            csv,
            fields,
        } => {
            let handler = reader::ThreadDispatch::new(filter, src_id);
            let reader = reader::Reader::new(trace.as_ref(), decoder, args.packet.format)?
                .with_handler(handler);
            let mut out = csv
                .map(conf::commands::Output::open)
                .transpose()?
                .map(either::Left)
                .unwrap_or(either::Right(stdout()));
            let fields: csv::Fields = fields.into();
            fields.write_header(&mut out)?;
            out.flush()?;

            let sink = Mutex::new(out.into());
            let queue = Default::default();
            let mut write_gen = reducer::FeederBuilder::new(&sink, &queue);

            std::thread::scope(|scope| {
                let res = reader.map(|r| {
                    let (src_id, receiver) = r?;
                    let mut tracer = tracer
                        .with_binary(program.clone().build(target)?)
                        .build::<riscv_etrace::types::stack::NoStack, _>()
                        .context("Could not set up tracer")?;
                    let mut writer = fields.writer(write_gen.build(src_id), src_id);
                    anyhow::Ok(scope.spawn(move || {
                        receiver.into_iter().try_for_each(|p| {
                            tracer
                                .process_payload(&p)
                                .context("Could not process payload")?;
                            tracer.by_ref().try_for_each(|i| {
                                let item = i.context("Error during trace")?;
                                writer.feed(item)
                            })
                        })?;
                        writer.flush()
                    }))
                });

                collect_threads(res)
            })
        }
        Command::Prof {
            filter,
            src_id,
            trace,
            program,
            profile,
        } => {
            let handler = reader::ThreadDispatch::new(filter, src_id);
            let reader = reader::Reader::new(trace.as_ref(), decoder, args.packet.format)?
                .with_handler(handler);
            let output = profile.unwrap_or_else(|| todo!()).open()?;
            let program = program.builder(target)?;

            let mut profile: HashMap<_, profile::Accumulator> = Default::default();
            let sink = Mutex::new(From::from(|f: profile::Fragment| {
                match profile.entry(f.context) {
                    hash_map::Entry::Occupied(mut e) => e
                        .get_mut()
                        .absorb_fragment(f)
                        .context("Could to absorb fragment"),
                    hash_map::Entry::Vacant(e) => {
                        e.insert(profile::Accumulator::new(f.profile, f.end.into()));
                        Ok(())
                    }
                }
            }));
            let queue = Default::default();
            let mut feeders = reducer::FeederBuilder::new(&sink, &queue);

            std::thread::scope(|scope| {
                let res = reader.map(|r| {
                    let (src_id, receiver) = r?;
                    let mut tracer = tracer
                        .with_binary(program.clone().build())
                        .build::<riscv_etrace::types::stack::NoStack, _>()
                        .context("Could not set up tracer")?;
                    let mut feeder = feeders.build(src_id);
                    anyhow::Ok(scope.spawn(move || {
                        let mut fragmenter = profile::Fragmenter::new();
                        receiver.into_iter().try_for_each(|p| {
                            tracer
                                .process_payload(&p)
                                .context("Could not process payload")?;
                            tracer.by_ref().try_for_each(|i| {
                                let item = i.context("Error during trace")?;
                                match fragmenter.process_item(&item) {
                                    Ok(Some(f)) => feeder.push(f),
                                    Ok(None) => Ok(()),
                                    Err(stack::Error::NoFrame) => {
                                        let frag = fragmenter.make_fragment(
                                            profile::FragmentEnd::StepOut(item.pc()),
                                        );
                                        feeder.push(frag)
                                    }
                                    Err(e) => Err(e.into()),
                                }
                            })
                        })
                    }))
                });

                collect_threads(res)
            })?;

            let mut writer = profile::callgrind::Writer::new(output, program.build());
            writer.write_header()?;
            profile.into_iter().try_for_each(|(c, a)| {
                writer.write_profile(a.into()).with_context(|| {
                    format!(
                        "Could not write profile for context {}, priv {}",
                        c.context, c.privilege,
                    )
                })
            })
        }
        Command::Stat { trace } => {
            let reader = reader::Reader::new(trace.as_ref(), decoder, args.packet.format)?;
            match args.packet.format {
                conf::packet::Format::Encap => encap_stat(reader),
                conf::packet::Format::Smi => smi_stat(reader),
            }
        }
        Command::About => {
            let bin_name = env!("CARGO_BIN_NAME");
            let version = env!("CARGO_PKG_VERSION");
            let description = env!("CARGO_PKG_DESCRIPTION");
            let mut out = stdout().lock();
            writeln!(out, "{bin_name} version {version}")?;
            writeln!(out, "{description}")?;
            writeln!(out, "Licensed under the Apache License, Version 2.0")?;
            writeln!(out)?;
            out.write_all(include_str!("../NOTICE").as_bytes())?;
            anyhow::Ok(())
        }
    };

    if res
        .as_ref()
        .err()
        .and_then(|e| e.downcast_ref::<std::io::Error>())
        .map(|e| e.kind())
        == Some(std::io::ErrorKind::BrokenPipe)
    {
        // The output may be piped into some other program that may exit before
        // we are done producing output. This is expected, especially when we
        // are paging output and produce way more data than the user is actually
        // interested in.
        return Ok(());
    }

    res
}

/// Process trace fragments
fn trace_fragments<R: Sync + Send>(
    mut reader: reader::Reader<reader::ThreadDispatch>,
    tracer: tracer::Builder,
    program: &binary::Builder,
    job_control: conf::job::Control,
    sink: &Mutex<reducer::Sink<R>>,
    task: &(impl Fn(u64, PayloadReceiver, Tracer, reducer::Feeder<R>) -> anyhow::Result<()> + Sync),
) -> anyhow::Result<()> {
    let queue = Default::default();

    std::thread::scope(|scope| {
        let (report, errors) = std::sync::mpsc::sync_channel(0);
        let (fragment_sink, fragments) = job_control.queue();
        (0..job_control.workers().get()).for_each(move |_| {
            let report = report.clone();
            let fragments = fragments.clone();
            scope.spawn(move || {
                let res = fragments.iter().try_for_each(|(s, r, o, f)| {
                    let tracer = tracer
                        .for_ioptions::<!>(o)
                        .context("Could not apply ioptions")?
                        .with_binary(program.clone().build())
                        .build()
                        .context("Could not set up tracer")?;
                    task(s, r, tracer, f)
                });
                if let Err(e) = res {
                    report.send(e).expect("Could not report error gracefully");
                }
            });
        });

        let mut feeder = reducer::FeederBuilder::new(&sink, &queue);
        let dummy_options = Arc::new(packet::unit::NoOptions);
        reader.try_for_each(|r| {
            let (src_id, receiver) = r?;
            if let Ok(e) = errors.try_recv() {
                return Err(e);
            }
            let feeder = feeder.build(src_id);
            fragment_sink
                .send((src_id, receiver, dummy_options.clone(), feeder))
                .map_err(|_| anyhow::anyhow!("Could not dispatch fragment"))
        })?;
        drop(fragment_sink);
        drop(reader);

        match errors.recv() {
            Ok(e) => Err(e),
            Err(_) => Ok(()),
        }
    })
}

type Tracer = tracer::Tracer<binary::MultiBin, types::stack::BoxStack, binary::Instruction>;

/// Process all items produced by this trcer
fn process_items<B, F, E>(
    tracer: &mut tracer::Tracer<B, types::stack::NoStack, binary::Instruction>,
    mut func: F,
) -> anyhow::Result<()>
where
    B: symbols::Provider<binary::Instruction>,
    B::Error: std::error::Error + Send + Sync + 'static,
    F: FnMut(tracer::item::Item<binary::Instruction>, &B) -> Result<(), E>,
    anyhow::Error: From<E>,
{
    while let Some(item) = tracer.next() {
        let item = item.context("Error during trace")?;
        func(item, tracer.binary())?;
    }
    Ok(())
}

/// Collect join handlers and handle anny errors
fn collect_threads<'s>(
    mut threads: impl Iterator<
        Item = anyhow::Result<std::thread::ScopedJoinHandle<'s, anyhow::Result<()>>>,
    >,
) -> anyhow::Result<()> {
    let mut join_handles = Vec::new();
    let res = threads.try_for_each(|t| {
        join_handles.push(t?);
        anyhow::Ok(())
    });

    if res.as_ref().map_err(|e| e.is::<reader::EarlyWorkerExit>()) == Err(false) {
        // We ran into some error during dispatch. Make sure that we
        // report _that_ rather than whtever the workers will report.
        return res;
    }

    // Make sure that all threads finish, and look through them for
    // errors.
    drop(threads);
    join_handles.into_iter().try_for_each(|t| {
        t.join()
            .map_err(|_| anyhow::anyhow!("Error in worker thread"))
            .flatten()
    })?;
    res
}

/// Collect and display stats for a trace file containint encap packets
fn encap_stat(reader: reader::Reader) -> anyhow::Result<()> {
    let mut normal: BTreeMap<_, u64> = Default::default();
    let mut null: BTreeMap<_, u64> = Default::default();
    reader.with_handler(stat::EncapHandler).try_for_each(|h| {
        match h? {
            stat::EncapHeader::Null(n) => *null.entry(n).or_default() += 1,
            stat::EncapHeader::Normal(n) => *normal.entry(n).or_default() += 1,
        };
        anyhow::Ok(())
    })?;
    if !normal.is_empty() {
        println!("Normal encapsulation structures:");
        let table = normal
            .into_iter()
            .map(|(h, v)| [h.flow.cell(), h.src_id.cell(), h.timestamp.cell(), v.cell()])
            .table()
            .title(["Flow", "SrcId", "Timestamp", "Count"]);
        cli_table::print_stdout(table)?;
    }
    if !null.is_empty() {
        println!("Null structures:");
        let table = null
            .into_iter()
            .map(|(h, v)| [h.flow.cell(), h.align.cell(), v.cell()])
            .table()
            .title(["Flow", "Align", "Count"]);
        cli_table::print_stdout(table)?;
    }
    Ok(())
}

/// Collect and display stats for a trace file containint SMI packets
fn smi_stat(reader: reader::Reader) -> anyhow::Result<()> {
    let mut packets: BTreeMap<_, u64> = Default::default();
    reader.with_handler(stat::SmiHandler).try_for_each(|h| {
        *packets.entry(h?).or_default() += 1;
        anyhow::Ok(())
    })?;
    if !packets.is_empty() {
        let table = packets
            .into_iter()
            .map(|(h, v)| {
                [
                    h.trace_type.cell(),
                    h.hart.cell(),
                    h.time_tag.cell(),
                    v.cell(),
                ]
            })
            .table()
            .title(["Trace type", "HART", "Time tag", "Count"]);
        cli_table::print_stdout(table)?;
    }
    Ok(())
}
