<img src=".github/readme-assets/tr-research.svg" width="64" height="64" alt="" />

# TR Research

[English](README.md)

在本机查看一批实验的进度，从一条结果打开产生它的那次运行。TR Research 基于 [OpenResearch](https://github.com/alphaXiv/OpenResearch) 独立维护，不是 alphaXiv 的官方发行版。**RC1 是源码候选版，不提供桌面安装包。**

## 查看一批实验

在本地普通项目中，打开 **工作区 → 研究 → 批次状态**，选择已有的批次目录。面板从 `state.json` 读取当前项目的轮次记录。没有关联目录时，面板不会拿实验数量估算进度。

一次运行已经结束，不代表整批实验已经结算。面板分别显示每轮的结算阶段和台账记录的核验结果。项目、实验和运行三个标识都与本机记录匹配时，才会出现通往原运行的链接。刷新不会改写台账，也不会重跑实验。`verified` 表示评测器记录了核验通过，不表示 TR Research 独立验证了研究结论。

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
