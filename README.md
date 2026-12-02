<img src=".github/readme-assets/tr-research.svg" width="64" height="64" alt="" />

# TR Research

[简体中文](README.zh.md)

Track a batch of experiments on your own machine and open the run behind a result. TR Research is an independently maintained fork of [OpenResearch](https://github.com/alphaXiv/OpenResearch), not an official alphaXiv release. **RC1 is a source release candidate; there is no desktop installer.**

## Check a batch

In a regular local project, choose **Workspace → Research → Batch status**. Use the folder picker to link an existing batch directory. The panel reads that project’s rounds from `state.json`. Until you link a directory, it shows no progress estimate.

A finished run and a settled batch are different things. Each round shows the status and evidence recorded in the batch file. When the project, experiment and run IDs match a local record, you can open that exact run. Refreshing the panel neither writes to the batch file nor starts another run. A `verified` label reports the evaluator’s decision, not an independent assessment by TR Research.

## Try it with four numbers

From the repository root, run this Python 3 example (standard library only):

```bash
python3 -I examples/public-batch/evaluate.py ./toy-batch --project example-project
```

To view the example in the panel, replace `example-project` with your local test project's ID before running the command, then select the new `toy-batch` directory. The script compares two prediction rules on four integers. Their mean absolute errors are **3.0** (constant) and **0.0** (linear). It writes `scores.json` and `state.json` and refuses to overwrite an existing directory. It creates no experiment runs, so there is no run link in this example.

## Build from source

Use the toolchain in the [development guide](AGENTS.md) and a separate test environment, not your everyday app database. Build both the CLI and its local run helper:

```bash
pnpm --dir ui install --frozen-lockfile
pnpm --dir ui build
cargo build --locked --bin orx --bin orx-host
cargo test --locked --bin orx commands::up::batch_status::tests
```

## Scope and credits

This candidate contains no real research data, account settings or private evaluators. It does not resume external schedulers or provide its own update service. Optional upstream services may still use the network when invoked.

Based on OpenResearch at `e9b80a6`. The [upstream README](README.upstream.md) documents the original project; its downloads and support channels are not TR Research releases or support. The original [MIT license and copyright notice](LICENSE) are retained. Third-party materials remain subject to their respective licenses.
