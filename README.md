<img src=".github/readme-assets/tr-research.svg" width="64" height="64" alt="" />

# TR Research

[简体中文](README.zh.md)

[OpenResearch](https://github.com/alphaXiv/OpenResearch) lets you run experiments. TR Research adds a local **Research** view alongside **Experiments** so you can see how far a batch has progressed, check which results the evaluator verified, and open the run behind a result.

- **Tell a finished run from a finished batch.** A run can end before its result is verified. Even if one round passes, the next round may not have started. The batch record shows where work stopped.
- **Open the run that produced the result.** If an experiment ran twice, the link opens the recorded attempt, not the latest one. If the project, experiment and run IDs don't all match, no link is shown.
- **Inspect progress without restarting work.** Opening or refreshing the panel reads the local batch record. It doesn't change the record, resume the scheduler or submit another run.

This fork is independently maintained, not an official alphaXiv release. **RC1 is a source release candidate; there is no desktop installer.**

## Check a batch

In a regular local project, choose **Workspace → Research → Batch status** and select an existing batch directory. The panel reads that project's rounds from `state.json`. Until you link a directory, it shows no progress estimate. A `verified` label reports the evaluator's decision, not an independent assessment by TR Research.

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
