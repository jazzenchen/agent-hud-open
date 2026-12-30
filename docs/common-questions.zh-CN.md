# 常见问题

- **该下载哪个文件？** 按系统选择安装包，核对来源并找到第一条会话，见[安装 Agent HUD](https://agenthud.app/docs/zh/getting-started/install/)。
- **为什么能看见余额却找不到对话？** 只有 API 密钥也能读到余额。先[检查本机客户端和会话](https://agenthud.app/docs/zh/troubleshooting/)，再[给已有会话发一条测试消息](https://agenthud.app/docs/zh/mcp/messaging/)。

- **Claude Code 和 Codex 的额度还剩多少，什么时候重置？** 每项额度都在屏幕边缘，带已用比例和重置时间。 [Claude Code](https://agenthud.app/guides/how-to-check-claude-code-usage?lang=cn) · [Codex](https://agenthud.app/guides/how-to-check-codex-usage?lang=cn)
- **Codex 额度为什么提前重置了？重置的时候能提醒我吗？** OpenAI 有时会提前重置额度。新读数确认重置后，Agent HUD 会提醒你。 [Codex 额度重置](https://agenthud.app/guides/codex-limit-reset?lang=cn)
- **额度能撑到重置吗？** 每项额度都显示消耗速度，以及照这个速度什么时候用完。 [额度预测](https://agenthud.app/guides/quota-windows?lang=cn)
- **能在 Mac 菜单栏或终端状态栏里看用量吗？** 菜单栏图标旁的数字是用得最多的那项，点开列出每项额度。 [菜单栏与状态栏](https://agenthud.app/guides/claude-code-codex-usage-menu-bar?lang=cn)
- **能在 MacBook 刘海上显示 Claude Code 和 Codex 吗？** 能：光晕显示额度，回复和请求从刘海处展开。没有刘海也能用。 [刘海上的 HUD](https://agenthud.app/guides/claude-code-codex-mac-notch?lang=cn)
- **Claude Code 或 Codex 跑完一轮，怎么提醒我？** HUD 上会弹出带着回复的提醒。指南里也写了两家自带的设置方法。 [Claude Code](https://agenthud.app/guides/claude-code-notifications-mac?lang=cn) · [Codex](https://agenthud.app/guides/codex-notifications-mac?lang=cn)
- **不切回终端，能批准权限请求吗？** 工具调用、提问和 Claude Code 的计划，都可以在 HUD 上回应。 [批准请求](https://agenthud.app/guides/client-hooks?lang=cn)
- **同时开了好几个会话，哪个在等我？** 面板列出你的会话，等你处理的排在最前。 [会话状态](https://agenthud.app/guides/checking-agent-status-on-mac?lang=cn)
- **一个会话用了多少 Token，大概花了多少钱？** 统计按会话、轮次和模型计 Token，并按官方定价估算花费。 [Token 与花费](https://agenthud.app/guides/token-usage-and-cost?lang=cn)
- **怎么用手机连上 Claude Code 或 Codex？** Agent HUD Remote 在 iPhone 和 Apple Watch 上读会话、发消息、回应请求。 [Agent HUD Remote](https://agenthud.app/guides/remote-sessions?lang=cn) · [几种办法对比](https://agenthud.app/guides/claude-code-from-phone-compared?lang=cn) · [官方远程连不上时](https://agenthud.app/guides/remote-control-not-working?lang=cn)
- **能在手机上跟进 Antigravity 或 DeepSeek Harness 吗？** 能，各自支持到什么程度写在指南里。 [Antigravity](https://agenthud.app/guides/antigravity-on-iphone?lang=cn) · [DeepSeek Harness](https://agenthud.app/guides/deepseek-harness-on-iphone?lang=cn)
- **Claude Code 和 Codex 能互相交接任务吗？** 通过内置的 MCP 服务，一个 agent 可以给另一个的会话发消息，或者开一个新会话。 [让 Claude Code 和 Codex 协作](https://agenthud.app/guides/claude-code-and-codex-together?lang=cn)
