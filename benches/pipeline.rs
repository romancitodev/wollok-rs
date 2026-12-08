use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use std::fs;
use std::hint::black_box;

use wollok_ast::ast::Scope;
use wollok_lexer::lexer::TokenStream;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

/// No `console.println` in these on purpose: criterion runs the body
/// hundreds of times per sample, and real stdout I/O inside that loop
/// is exactly what causes noisy outliers (buffering/flush/scheduling),
/// not VM variance. `bench/corpus/` (with printing) is for the
/// one-shot CLI comparison against wollok-ts, not this.
fn fixture(name: &str) -> String {
  fs::read_to_string(format!("benches/fixtures/{name}.wlk")).expect("fixture missing")
}

fn bench_fixture(c: &mut Criterion, name: &str) {
  let src = fixture(name);

  c.bench_function(&format!("parse/{name}"), |b| {
    b.iter(|| {
      let tokens = TokenStream::new(black_box(&src));
      black_box(Scope::from_tokens(name, tokens).expect("lexical error"))
    });
  });

  c.bench_function(&format!("parse+compile/{name}"), |b| {
    b.iter(|| {
      let tokens = TokenStream::new(black_box(&src));
      let scope = Scope::from_tokens(name, tokens).expect("lexical error");
      let mut vm = Vm::new();
      wollok_std::install(&mut vm);
      black_box(
        wollok_compiler::compile(&scope, &vm.builtin_sources, &vm.natives).expect("compile failed"),
      )
    });
  });

  c.bench_function(&format!("parse+compile+run/{name}"), |b| {
    b.iter(|| {
      let tokens = TokenStream::new(black_box(&src));
      let scope = Scope::from_tokens(name, tokens).expect("lexical error");
      let mut vm = Vm::new();
      wollok_std::install(&mut vm);
      let compiled =
        wollok_compiler::compile(&scope, &vm.builtin_sources, &vm.natives).expect("compile failed");
      vm.load(&compiled.program);
      black_box(vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]))
    });
  });

  c.bench_function(&format!("run/{name}"), |b| {
    let scope = Scope::from_tokens(name, TokenStream::new(&src)).expect("lexical error");
    let mut vm = Vm::new();
    wollok_std::install(&mut vm);
    let compiled = wollok_compiler::compile(&scope, &vm.builtin_sources, &vm.natives)
      .expect("compilation failed");

    b.iter_batched(
      || {
        let mut vm = Vm::new();
        wollok_std::install(&mut vm);
        vm.load(&compiled.program);
        vm
      },
      |mut vm| {
        black_box(vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]));
        vm
      },
      BatchSize::SmallInput,
    );
  });
}

fn bench_parse_scaling(c: &mut Criterion) {
  let mut group = c.benchmark_group("parse_scaling");
  group.sample_size(100);

  for fx in ["mensajes", "optional"] {
    let base = fixture(fx);
    for copies in [1, 12, 42] {
      let src = base.repeat(copies);
      group.throughput(Throughput::Bytes(src.len() as u64));
      // Lexer alone: `parse/N` minus this is what the parser itself costs.
      group.bench_function(format!("lex/{fx}/{copies}"), |b| {
        b.iter(|| black_box(TokenStream::new(black_box(&src)).collect_all()));
      });
      group.bench_function(format!("parse/{fx}/{copies}"), |b| {
        b.iter(|| {
          let tokens = TokenStream::new(black_box(&src));
          black_box(Scope::from_tokens("scaling", tokens).expect("lexical error"))
        });
      });
    }
  }
  group.finish();
}

fn benches(c: &mut Criterion) {
  bench_fixture(c, "aritmetica");
  bench_fixture(c, "mensajes");
  bench_fixture(c, "recursion");
  bench_parse_scaling(c);
}

criterion_group!(pipeline, benches);
criterion_main!(pipeline);
