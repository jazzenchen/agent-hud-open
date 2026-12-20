# Model list prices

Use the standard synchronous text prices for each API. The snapshot date in
[catalog.json](catalog.json) also invalidates saved session estimates. Advance
it when updating rates or aliases. Old sessions use today's estimate for their
recorded calls. This cannot recover an invoice, discounts, missing usage or a
model that was never recorded. Keep the last known list for retired models.

| Vendor | Reference and conventions |
| --- | --- |
| OpenAI | [Standard](https://developers.openai.com/api/docs/pricing/) and [6.2 Astra](https://developers.openai.com/api/docs/models/gpt-6.2-astra). Use 30-minute writes for GPT-6. Long pricing begins above 272,000 prompt tokens. |
| Anthropic | [Pricing](https://platform.claude.com/docs/en/about-claude/pricing) and [model IDs](https://platform.claude.com/docs/en/about-claude/models/overview). Retain the one-hour write estimate when TTL is unavailable. |
| Google | [Gemini API](https://aistudio.google.com/docs/pricing). Use the rates in effect on the snapshot date. Recheck [Flash 3.8](https://aistudio.google.com/docs/models/gemini-3.8-flash) on January 1, 2027 and Gemini 4 cache writes on January 12. Antigravity plan access alone does not establish an API price. |
| DeepSeek | [USD](https://api-docs.deepseek.com/quick_start/pricing) and [CNY](https://api-docs.deepseek.com/zh-cn/quick_start/pricing). Store off-peak rates and apply the time factor once. |
| xAI | [Grok pricing](https://docs.grok.com/developers/pricing), including the 200k boundary. |
| GLM | [International](https://docs.z.ai/guides/overview/pricing) and [China](https://bigmodel.cn/pricing). |
| Moonshot | [Kimi international](https://platform.kimi.ai/) and [China](https://platform.kimi.com/). Highspeed has its own rates. |
| Qwen | [International](https://www.alibabacloud.com/help/en/model-studio/model-pricing) and [China](https://help.aliyun.com/zh/model-studio/model-pricing). See [Max cache hits](https://www.alibabacloud.com/blog/qwen4-max-one-flagship-for-complex-work-at-a-price-that-scales_603806), [China](https://help.aliyun.com/zh/model-studio/model-routing) and [35B](https://www.alibabacloud.com/help/en/model-studio/qwen4-35b-a3b). Estimate international Max five-minute writes at the same 1.25× ratio as the [China five-minute price](https://developer.aliyun.com/article/1801666). |
| MiniMax | [International](https://platform.minimax.io/docs/pricing/overview) and [China](https://platform.minimax.cn/docs/pricing/overview). Use first-party hosting. |
| Xiaomi | [MiMo](https://mimo.mi.com/docs/price). Retain prior USD rates where the public page only quotes CNY. |

Do not strip provider paths, route IDs or arbitrary suffixes. Aliases map
directly to a canonical ID after case, snapshot date and window normalization.
