# TR Research Workspace — source candidate RC1

TR 是基于 [alphaXiv/OpenResearch](https://github.com/alphaXiv/OpenResearch) 的独立修改版，不是 alphaXiv 的官方项目或发行包。上游基线：`e9b80a661ef260729816b3e2675f2143f64ffa34`。保留原始 [MIT 版权声明及许可](LICENSE)，第三方文件仍适用各自的许可。

**这是供审查的源码，不是桌面安装包。** 本候选只移植了通用的本地研究入口、批次状态和原运行证据跳转。它不会替你提交候选或恢复外部调度，也不包含真实项目、实验结果、私有评测器、机构标志或任何账号配置。原版的其他文档和产品名称保留作上游参考；其中的下载、反馈、服务与发行说明不代表本候选的下载或支持渠道。

## 三分钟理解这一版

1. 在本地普通项目打开 **Workspace → Research**（工作区 → 研究）。它与 Experiments 同级；示例项目、临时聊天与远程工作区不显示这一入口。
2. 展开 **Batch status**。没有绑定时显示未关联，不按实验数量推测进度。在原生选择器中选已有的批次目录后，从 `state.json` 读取此项目的轮次摘要。绑定保存在本机，不会写回台账。
3. 每轮分别显示结算阶段与台账报告的证据状态；只有项目、实验、运行三者都能与现有记录匹配时才出现原运行按钮。**台账的 verified 不是 TR 对任意算法独立认证的标章。** 查看与刷新不创建运行。

## 完全合成的评测与台账

要求 Python 3，仅用标准库。在源码根目录执行：

```bash
python3 -I examples/public-batch/evaluate.py ./toy-batch --project example-project
```

示例用两个预测规则对同一组四个整数打分，指标是平均绝对误差，越低越好。输出 `scores.json` 和 `state.json`；目录已存在则拒绝覆盖。对照结果：常数规则 3.0，线性规则 0.0。要在自己的**临时测试项目**中绑定，请将 `example-project` 换成该项目的 ID。这个示例没有实际提交 OpenResearch 运行，因此也不会伪造原运行按钮。

## 构建与审查

使用 [上游开发说明](AGENTS.md)中的 Rust、Node 和 pnpm 版本。建议在单独的用户环境或临时测试数据目录验证，不要指向日常桌面应用数据库。

```bash
pnpm --dir ui install --frozen-lockfile
```
```bash
pnpm --dir ui build
```
```bash
cargo build --locked --bin orx
```
```bash
cargo test --locked --bin orx commands::up::batch_status::tests
```

RC1 不提供签名安装包或自己的更新站；未启用上游 GitHub Actions、自动安装更新或应用内问题反馈按钮。没有修改上游代码中明确由用户触发的其他在线服务；不要把本候选当作断网环境或独立托管的全套服务。上游原始 README 在 [README.upstream.md](README.upstream.md)。本版不含私有版的想法图谱、协议导入、自动核验后端和多人结论工作流。公开发布前请确认名称、依赖与第三方素材授权，并指定独立维护渠道。
