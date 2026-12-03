<img src=".github/readme-assets/tr-research.svg" width="64" height="64" alt="" />

# TR Research

[English](README.md)

[OpenResearch](https://github.com/alphaXiv/OpenResearch) 用来运行实验。TR Research 在「实验」旁新增了本地「研究」入口，帮你看清一批实验进行到哪一轮、哪些结果已通过评测器核验，并能从一条结果打开产生它的那次运行。

- **分清一次运行结束和整批实验完成。** 程序跑完，结果可能还在等核验；某一轮通过，也不代表下一轮已经开始。批次记录能告诉你，工作实际停在哪一步。
- **找到产生结果的那次运行。** 即使同一实验跑了两次，结果链接指向的也是记录里的那一次，而不是最新一次。项目、实验和运行三个标识对不上时，不显示链接。
- **查看进度，不干扰实验。** 打开或刷新面板只读取本机批次记录：不改写记录，不恢复调度，也不提交新的运行。

本项目独立维护，不是 alphaXiv 的官方发行版。**RC1 是源码候选版，不提供桌面安装包。**

## 查看一批实验

在本地普通项目中，打开 **工作区 → 研究 → 批次状态**，选择已有的批次目录。面板从 `state.json` 读取当前项目的轮次记录；没有关联目录时，不会拿实验数量估算进度。`verified` 表示评测器记录了核验通过，不表示 TR Research 独立验证了研究结论。

## 用四个整数试一次

在源码根目录运行以下命令，只需要 Python 3 标准库：

```bash
python3 -I examples/public-batch/evaluate.py ./toy-batch --project example-project
```

要在面板里查看示例，先把 `example-project` 换成本地测试项目的 ID，执行命令后再选择新建的 `toy-batch` 目录。示例用两个规则预测同一组四个整数：常数规则的平均绝对误差是 **3.0**，线性规则是 **0.0**。脚本写出 `scores.json` 和 `state.json`，不会覆盖已有目录。它没有提交实验，所以示例里不会出现原运行链接。

## 从源码构建

按[开发说明](AGENTS.md)准备工具，在独立测试环境中构建，不要使用日常桌面应用的数据库。本地运行需要同时构建命令行程序和运行助手：

```bash
pnpm --dir ui install --frozen-lockfile
pnpm --dir ui build
cargo build --locked --bin orx --bin orx-host
cargo test --locked --bin orx commands::up::batch_status::tests
```

## 范围与署名

本版不含真实研究数据、账号配置或私有评测器，不会恢复外部批次调度，也不提供自己的更新服务。主动使用上游的可选在线功能时，仍可能访问网络。

源码基于 OpenResearch 提交 `e9b80a6`。[上游原版说明](README.upstream.md)中的下载和支持渠道属于原项目，不是 TR Research 的发布渠道。保留原始 [MIT 许可与版权声明](LICENSE)；第三方素材仍适用各自的许可。
