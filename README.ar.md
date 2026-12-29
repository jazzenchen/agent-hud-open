<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>مساحة عمل واحدة لوكلاء الذكاء الاصطناعي لديك.</strong><br>
  على شاشتك. على هاتفك. على معصمك.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="نزّل Agent HUD لجهاز Mac" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone و Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="ابنِ Agent HUD من المصدر" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">الموقع</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#المجتمع">مجموعة WeChat</a> · <a href="#الوكلاء-المدعومون">الوكلاء المدعومون</a> · <a href="docs/README.md">التوثيق</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <strong>العربية</strong>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="صفحة Agent HUD في نافذة متصفح على عنوان هذا الحاسوب نفسه. على اليسار، جلسات الحاسوب مجمّعة حسب المشروع، لكل منها شعار وكيلها، وجلسة بدأت من جلسة أخرى مدرجة تحت الجلسة الأصلية، وجلستان عليهما علامة «1 waiting». في الوسط، محادثة Claude Code فيها طلب تشغيل اختبارات إتمام الشراء (checkout) مع زرّي Deny و Allow، وتحت مربع الرد خيارات النموذج والتفكير والصلاحيات. على اليمين، علامة التبويب Timeline: أدوار الجلسة على خط واحد ورسائلها مع وكلاء آخرين متفرعة منه، وتظهر +2 حيث تُطوى فروع أخرى معًا. في أسفل اليسار، حصة كل وكيل أو رصيده." width="838"><br>
  <sub>جلسات كل وكيل في صفحة واحدة، يقدّمها حاسوبك نفسه · بيانات تجريبية</sub>
</p>

يعمل وكلاؤك على حاسوبك. يجمعهم Agent HUD في مكان واحد: اعرف مَن يعمل ومَن ينتظر، وتابع محادثة من حيث توقفت، واتخذ القرار التالي. وأنت على مكتبك، وبعد أن تغادره.

## التثبيت

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac, with Homebrew
npx @agenthud/install                            # Mac, Windows or Linux, with Node.js
```

أو نزّل [الإصدار](https://agenthud.app/mac). وإن كان Agent HUD مفيدًا لك، فإن النجمة تساعد الآخرين على العثور عليه.

## مساحة عمل واحدة، في أي متصفح.

**كل الجلسات في مكان واحد.** يقدّم [الإصدار](https://agenthud.app/mac) الصفحة أعلاه من حاسوبك نفسه. افتحها على هذا الحاسوب، أو على هاتف أو جهاز لوحي أو حاسوب آخر على الشبكة نفسها.

- **اعرف مَن ينتظر**: كل جلسة، مجمّعة حسب المشروع، مع شعار وكيلها.
- **وافق من مكانك**: اسمح باستدعاء أداة أو ارفضه، أو أجب عن سؤال، أو ردّ، أو ابدأ جلسة جديدة.
- **راقب سير العمل**: الخطة وهي تتقدم، وما غيّره الوكيل في كل ملف.

## على شاشتك.

**وكلاؤك في لمحة.** تخبرك حافة شاشتك بمن لا يزال مشغولًا، ومن أنهى عمله، ومن ينتظرك.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="جولة في Agent HUD عند شق شاشة MacBook (notch). يتنفس التوهج في مقاطع الحصص الحمراء والصفراء والخضراء. يفتح تحريك المؤشر فوقه اللوحة على حصص Claude و Codex، ورصيد DeepSeek، ورموز آخر 24 ساعة، والجلسات، وتحوّل نقرة حصص Claude إلى معدلات الاستنزاف. ثم يطلب Claude تشغيل مجموعة الاختبارات فيُجاب بـ Allow once، ويصل ردّه تذكيرًا بعنوان New reply تعرض بطاقته Return to session" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="جولة في وضع Simple على الحافة اليسرى للشاشة. تستقر شعارات خمسة وكلاء داخل حلقات الحصص، ثم تعرض النسب المئوية ورصيدًا. يكتب تحريك المؤشر فوق شعار حصص ذلك الوكيل في سطر واحد، وتفتح النقرة بطاقة Claude بحدودها ومعدلات استنزافها وأعمدة رموز آخر 24 ساعة. يُجاب عن طلب صلاحية بـ Allow once، ويُفتح تذكير New reply مع Return to session، ثم يُسحب HUD إلى الحافة العليا ويعود" width="380"><br>
  <sub>وضع Notch عند شق شاشة MacBook · وضع Simple على أي حافة شاشة · بيانات تجريبية</sub>
</p>

- **التوهج**: لون واحد لكل وكيل، يُحدَّد من الحصة الأكثر استخدامًا لديه. أخضر، وأصفر ابتداءً من استخدام 70%، وأحمر ابتداءً من 90%.
- **تحريك المؤشر**: الحصص مع مواعيد إعادة تعيينها، والأرصدة، ورموز (tokens) آخر 24 ساعة، والجلسات.
- **الطلبات**: وافق أو ارفض أو أجب مباشرة في HUD، ثم عُد إلى الجلسة بنقرة واحدة.

## على هاتفك.

**لا تتوقف حين تلزم القرارات.** على iPhone، تحقق من التقدم، واقرأ الردود، وتابع المحادثة. وحين يصل وكيل إلى ما لا يقرره غيرك، تجيب عنه هناك.

<p align="center">
  <img src="docs/art/phone.png" alt="Agent HUD على iPhone. Home: الحد الأسبوعي لـ Claude وطلب ينتظر الموافقة. Sessions: رموز اليوم والجلسات حسب المشروع، وجلسة بدأت من جلسة أخرى مدرجة تحت الجلسة الأصلية. صفحة جلسة بعلامات التبويب Conversation و Timeline و Tasks و Changes، والطلب ظاهر في المحادثة." width="838">
</p>

## على معصمك.

**ابدأ من معصمك، وتابع على iPhone.** ارفع معصمك وقل فكرة، فتصبح جلسة على جهاز Mac في المنزل. ويعود الرد إلى ساعتك.

<p align="center">
  <img src="docs/art/watch.png" alt="أربع شاشات على Apple Watch: تسجيل ملاحظة جديدة؛ نص الملاحظة مع الزر Send to an agent؛ Send to Claude or Codex؛ الملاحظة وعليها العبارة Codex has replied." width="838"><br>
  <sub>تتحول ملاحظة تُقال على Apple Watch إلى جلسة Codex على جهاز Mac · يحتاج الهاتف والساعة خارج المنزل إلى <a href="#agent-hud-remote">Agent HUD Remote</a></sub>
</p>

## دع وكلاءك يتحدث بعضهم إلى بعض.

**تابع محادثة.** حين يدير Agent HUD جلسة Claude Code أو Codex متوافقة، يمكنك اختيار النموذج وجهد الاستدلال للدور (turn) التالي. يحاول الزر **Hand back** إعادة فتح العميل (client) الأصلي. وإذا كان Claude Desktop ينتظر رسالتك الأولى، فإن رسائل الوكلاء المصفوفة في قائمة الانتظار تأتي بعد ذلك الدور الأول.

**رسائل تنتظرك.** ضع رسالة في قائمة الانتظار للجلسة الأصلية، أو اعرض المحادثة، أو أرسل الرسالة إلى جلسة جديدة من دون سجلّ المحادثة. يوقف الزر **Cancel sending** محاولات التسليم اللاحقة من Agent HUD. ومع ذلك، قد تُنفَّذ رسالة قبِلها العميل بالفعل.

**وكلاؤك يستخدمون Agent HUD أيضًا.** عبر خادم MCP (server) المضمّن فيه، يستطيع Claude Code أن يطلب من جلسة Codex مراجعة تغيير ويتلقى الإجابة، أو أن يبدأ جلسة جديدة ويسلّمها المهمة.

- **رسالة، لا المحادثة**: لا ينتقل إلا ما يكتبه الوكيل. أما المشروع نفسه فهو السياق المشترك.
- **ابنِ واجهتك بنفسك**: أخبر وكيلًا كيف تريد أن يبدو HUD، وشاهد المعاينة، واضغط **Save** للاحتفاظ بها.

[مراسلة الوكلاء بعضهم لبعض](https://agenthud.app/docs/en/mcp/messaging/)

## الوكلاء المدعومون

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="شعارات الوكلاء الذين يدعمهم Agent HUD، في صف واحد. تمر موجة عبرها: يتحول كل شعار إلى الروبوت (bot) الخاص به ويعمل، ويقفز قليل منها مع علامة تعجب لطلب الموافقة، ثم تبتسم عند الانتهاء وتعود شعارات" width="840">
  </picture>
</p>

ثبّت الوكلاء الذين تريد متابعتهم وسجّل الدخول إليهم؛ ويعثر Agent HUD عليهم بنفسه. هؤلاء الأربعة يفعلون كل شيء:

| الوكيل | الحصة | الحالة المباشرة | الموافقات | الأسئلة | الردود | العودة بنقرة واحدة | رسائل الوكلاء |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | اختيارية | اختيارية | اختيارية | التطبيق | اختيارية |
| **DeepSeek&nbsp;Harness** | الرصيد | ✓ | ✓ | ✓ | ✓ | النافذة | ✓ |

**مشكلة معروفة: Antigravity.** الميزات المعلَّمة بـ«اختيارية» أعلاه معطّلة افتراضيًا. يمكن أن يعمل Agent HUD مع Antigravity بطريقتين. تفعّل إحداهما يدويًا من Settings → Agents → Antigravity → Route، بعد أن تقرأ المخاطر التي تنطوي عليها، والقرار قرارك.

- **سطر أوامر Antigravity، وهو `agy` (موصى به).** [شروط Google](https://antigravity.google/terms) تسمح به. يمكنك بدء جلسة، وعرض النماذج، وتحديث حصتك، وإرسال متابعات إلى جلسات CLI التي يديرها Agent HUD. ويتطلب التفاعل مع Antigravity Desktop أو IDE وجود خادم اللغة (language server)، حتى حين تكون المحادثة خاملة. في `agy` خطأ معروف (bug): منذ الإصدار 1.5.17، يمكن لمثيل `agy` بدأ تشغيله حديثًا أن يستولي على محادثة يشغّلها مثيل `agy` آخر ([antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884))، وقد يؤدي ذلك إلى تعطيل عملك واستهلاك الحصة، وأحيانًا بكميات كبيرة. أعدنا إنتاج المشكلة على الإصدارين 1.5.18 و 1.5.21 ولم نجد طريقة لمنعها من الخارج، لذا ننصح باستخدام هذا المسار فقط حين لا تعمل أي جلسة Antigravity CLI أخرى.
- **خادم اللغة المحلي في Antigravity.** يوفّر كل الميزات الاختيارية أعلاه، في تطبيق سطح المكتب أيضًا. قال دعم Google إن تطبيقات الأطراف الثالثة [يجب ألا تستدعي هذه الواجهة الداخلية أبدًا](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)، وإن شروط Google لا تسمح إلا بالواجهات المدعومة وتنص على أن Google قد تعلّق وصولك إلى Antigravity عند مخالفتها، مع إتاحة طريقة للاستئناف. نوصي باستخدام `agy` بدلًا من ذلك.

مع أي من المسارين أو بدونهما، تفتح العودة بنقرة واحدة تطبيق Antigravity أو مجلد الجلسة، لا المحادثة نفسها بالضبط، ولا يقرأ Agent HUD أبدًا تسجيل الدخول المحفوظ في Antigravity. وبدون تفعيل أي مسار، تظل الجلسات والرموز والحالة المباشرة والحصة من سطر الحالة في CLI تعمل؛ أما على Windows، حيث لا يمكن تثبيت سطر الحالة، فتحتاج الحصة إلى أحد المسارين. للمزيد: [سؤالنا إلى Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) و [&lrm;#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary dir="rtl"><strong>الوكلاء الآخرون وعددهم 25، وما يعمل مع كل منهم</strong></summary>

| الوكيل | الرموز والجلسات | الحصة | الحالة المباشرة | الموافقات | الأسئلة | الردود | العودة بنقرة واحدة | الأدوار والاستدعاءات | رسائل الوكلاء |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | الرصيد | ✓ | ✓ | ✓ | ✓ | النافذة | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | اختيارية | اختيارية | اختيارية | التطبيق | ✓ | اختيارية |
| **Gemini&nbsp;Desktop** | الجلسات | يدوية |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | محدودة |
| **Grok&nbsp;CLI** | ✓ | ✓ | ✓ |  |  | ✓ |  |  |  |
| **Grok&nbsp;Bot** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  |  |
| **GitHub&nbsp;Copilot&nbsp;CLI** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  |  |  |
| **OpenCode** | ✓ | ✓ |  |  |  | ✓ | ✓ |  | ✓ |
| **Kilo&nbsp;Code** | ✓ |  |  |  |  | ✓ | ✓ |  |  |
| **MiMo&nbsp;Code** | ✓ |  |  |  |  | ✓ | ✓ |  |  |
| **Kimi** | ✓ | ✓ | ✓ |  |  | ✓ |  |  | ✓ |
| **Pi** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | ✓ |
| **Oh&nbsp;My&nbsp;Pi** | ✓ |  | ✓ |  |  | ✓ | ✓ |  |  |
| **OpenClaw** | ✓ |  |  |  |  |  |  |  |  |
| **Hermes&nbsp;Agent** | ✓ | ✓ | ✓ |  |  | ✓ |  |  |  |
| **Factory&nbsp;Droid** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  |  |  |
| **TRAE** | الجلسات | ✓ | ✓ |  |  | ✓ |  |  | محدودة |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | محدودة |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | محدودة |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | محدودة |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

يعرض Gemini Desktop على macOS المحادثات المخزّنة مؤقتًا بحسب المعرّف المحلي (local ID) ويفتحها في Gemini. ويُعرَّف Task بمجلد مهمة محلي. ويشفّر Gemini العناوين والرسائل. الخيار **Quota and Task approval alerts** معطّل افتراضيًا. فعّله في Agent HUD ضمن **Settings → Agents → Gemini Desktop** وامنح صلاحية Accessibility عند الطلب. لقراءة الحصة، افتح **Settings → Usage limits** في واجهة Gemini الإنجليزية ثم حدّث في Agent HUD. يشارك وضع Code جلسات Antigravity، وتُحتسب مرة واحدة ضمن Antigravity. وعند تفعيل Accessibility، ينبّهك HUD أيضًا إلى بطاقات صلاحيات مجلد Task الظاهرة في Gemini. وافق أو ألغِ في Gemini.

تعني المراسلة **المحدودة** أن الرسالة لا تدخل إلا حين ينتهي أحد أدوار الجلسة: فلا تتلقاها جلسة خاملة حتى تبدأ دورًا آخر فيها.

**في Kimi**: ما دام تطبيق Kimi Code أو `kimi web` مفتوحًا، تتلقى جلسة Kimi Code الخاملة الرسالة فورًا، ويمكن للوكلاء بدء جلسات Kimi Code جديدة. هذا مفعّل افتراضيًا؛ ولإيقافه، أوقف خادم KAP الخاص بـ Kimi Code من Settings → Agents → Kimi Code. يستخدم Agent HUD [KAP، البروتوكول الذي يوثّقه Kimi للوكلاء الآخرين](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html)، ولا يشغّل Kimi Code بنفسه أبدًا. ومع إيقافه، أو مع إغلاق Kimi Code، تدخل الرسالة حين ينتهي أحد أدوار الجلسة.

أيضًا: حصص باقات **GLM Coding Plan** و **OpenCode Go** و **MiniMax** و **Volcengine Ark**. يتضمن Qoder كلًا من Qoder CN و QoderWork، ويتضمن TRAE المنتج TRAE CN، ويتضمن Devin واجهة سطر الأوامر (CLI) و Devin Desktop. تتطلب موافقات Codex CLI أن يكون الخطّاف (hook) الخاص به موثوقًا به في Codex (أما موافقات تطبيق Codex فلا تتطلب شيئًا)، وتتطلب موافقات DeepSeek Harness وأسئلته إضافة (plugin) Agent HUD (Settings → Agents → DeepSeek)، ويُفعَّل كل من موافقات Copilot وحصته في Settings. تظهر حصص Qoder و WorkBuddy و TRAE بعد تسجيل الدخول إلى موقع المزوّد في نافذة Agent HUD نفسها. لا يبلّغ TRAE عن أي رموز، لذا تظهر جلساته فقط، ويشغّل خطّافات Agent HUD متى فعّلت خطّافاته العامة. يسجّل Qoder الرموز، وبالتالي أدواره، فقط لنموذج يعمل بمفتاحك الخاص أو عند تعيين `QODER_EXPOSE_TOKEN_USAGE`. وتتطلب العودة إلى جزء في الطرفية (terminal pane) برنامج iTerm2، ويفتح Cursor محادثة الوكيل السحابي لكنه يفتح مجلد المحادثة المحلية فقط. تُظهر العودة بنقرة واحدة في DeepSeek Harness نافذة تطبيق سطح المكتب الخاص به في المقدمة على macOS و Windows، لا الجلسة نفسها؛ وعلى Windows يسمّي الرابط الجلسة بالفعل، تحسبًا لدعم Harness ذلك لاحقًا. الوكيل المعلَّم بـ«محدودة» ضمن [رسائل الوكلاء](https://agenthud.app/docs/en/mcp/messaging/) لا يتلقى رسالة إلا حين ينتهي أحد أدواره، لا وهو خامل، ولا يمكن بدؤه في جلسة جديدة؛ ولا تتلقى الرسالة وهي خاملة إلا جلسة Qoder CLI تفاعلية. يستقبل OpenCode 2 و Qoder CN و QoderWork رسائل الوكلاء ولا يرسلها. تحتاج حصة Factory Droid إلى مفتاح Factory API، وتأتي حصص Devin من ذاكرة التخزين المؤقت المحلية في CLI الخاص به. تأتي رموز Cursor من Cursor 3.27 أو إصدار أحدث. تعمل روبوتات (bots) Grok Bot على خوادم Cursor، التي تبلّغ عن الرموز اليومية لكل روبوت؛ أما الحساب المدمج في SuperGrok فلا يبلّغ عن أي منها، لذا تظهر جلساته فقط. تأتي حصة Grok Bot الأسبوعية من الخوادم نفسها حين يكون Cursor مسجّلًا الدخول إلى حساب Bot، وإلا فمن ذاكرة التخزين المؤقت الخاصة بـ Bot، التي لا يحدّثها إلا أثناء الاستخدام. للحساب المدمج في SuperGrok حد أسبوعي واحد لـ Cursor و Grok Bot، ويعرضه قسم Cursor كما يعرضه Cursor.

</details>

## اعرف استهلاكك للرموز.

**تخبرك الحصص بكم تبقّى. ويُظهر لك استهلاك الرموز كيف أُنفق**: أي الوكلاء والنماذج والجلسات، وكيف تغيّر ذلك مع الزمن.

<p align="center">
  <img src="docs/art/statistics.png" alt="نافذة Statistics على مدى سنة: الرموز، وقيمتها بأسعار القائمة لـ API، وكم مرة غطّت الباقات تكلفتها، وسنة من الأيام على شكل خريطة حرارية، والرموز بحسب اليوم مكدّسة بحسب النموذج، ونسبة كل وكيل." width="838">
</p>

| البُعد | ما يمكنك تتبعه |
| --- | --- |
| **الوقت** | اليوم، أو آخر 7 أيام، أو آخر 30 يومًا، أو آخر 90 يومًا، أو سنة. يبقى كل رمز على حاسوبك. |
| **الوكلاء&nbsp;والنماذج** | نسبة كل وكيل، ورموزه وتكلفته، والنماذج التي تقف وراءها. |
| **الجلسات&nbsp;والأدوار** | رموز الجلسة مع الجزء الخاص بوكلائها الفرعيين، ومقدار امتلاء السياق، وإصابات ذاكرة التخزين المؤقت. |
| **التكلفة&nbsp;والباقات** | تقدير بسعر القائمة، وما كان سيكلّفه استخدام كل باقة بأسعار API. |

## استهلاك منخفض للموارد.

**يعمل HUD طوال اليوم، لذا فإن خفّته جزء من التجربة.** قياسات على جهاز Mac حقيقي في وضع الخمول، وليست ادعاءات:

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>نحو 7%</h3>من نواة معالج واحدة</td>
    <td align="center" width="33%"><h3>نحو 240 MB</h3>من الذاكرة</td>
    <td align="center" width="33%"><h3>نحو 0.1 Wh</h3>خلال يوم من 8 ساعات</td>
  </tr>
</table>

مبني بـ Tauri 2: نواة بلغة Rust، وواجهة React، وطبقة أصلية (native) رفيعة لكل نظام. يعمل حاليًا على macOS و Windows؛ أما دعم Linux ففي مرحلة المعاينة. [كيف يُقاس ذلك](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**وكلاؤك أينما كنت.** على الشبكة نفسها، كل ما عليه علامة ✓ مجاني. ينقله Remote إلى أي شبكة عبر iCloud الخاص بك، ويضيف ما عليه علامة ★.

| &rlm; | iPhone | Apple Watch |
| --- | :---: | :---: |
| الحصص والأرصدة وإحصاءات الرموز والجلسات | ✓ | ✓ |
| المحادثات، والرسائل إلى وكلائك | ★ | ★ |
| استدعاءات الأدوات والأسئلة والخطط | ★ | ★ |
| ملاحظة منطوقة تتحول إلى جلسة جديدة | ★ | ★ |
| التنبيهات و Live Activities | ★ | ★ |

<sub>✓ مجاني الاستخدام · ★ يحتاج إلى اشتراك</sub>

**أتمم الشراء في App Store**، داخل تطبيق iPhone: [البر الرئيسي للصين](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [دولي](https://apps.apple.com/us/app/agent-hud/id6812113619)

## حافظ على أمان بياناتك.

- **يُقرأ على حاسوبك**: السجلات التي يحتفظ بها وكلاؤك أصلًا. ويبقى سجل الاستخدام في قاعدة بيانات محلية.
- **يُقرأ من كل مزوّد**: الحصص والأرصدة، بتسجيل دخول الوكيل الحالي. ولا تؤدي أي عملية قراءة إلى إرسال رسالة إلى نموذج.
- **المرفوع**: لا شيء، إذا كان التطبيق مبنيًا من هذا الكود المصدري.

ما يرسله الإصدار إلى iPhone و Apple Watch، وكيف يُشفَّر: [بياناتك](docs/data.md).

## المجتمع

نرحب بالأسئلة والأفكار وتقارير الأخطاء على [Discord](https://discord.gg/cpTPDgWwXR)، وعلى [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen)، وفي مجموعة WeChat، أو في [المشكلات (issues)](https://github.com/jazzenchen/agent-hud-open/issues).

امسح الرمز بـ WeChat للانضمام إلى **Agent Hud 交流 02**.

<p><img src="docs/art/wechat-group.png" alt="رمز QR لمجموعة Agent Hud 交流 02 على WeChat" width="220"></p>

الرمز صالح حتى 31 ديسمبر 2026 (بتوقيت الصين). وإذا انتهت صلاحية الرمز أو امتلأت المجموعة، فتجدني على Discord.

## المزيد

[قريبًا](docs/roadmap.md) · [الأسئلة الشائعة](docs/common-questions.md) · [البناء من المصدر](docs/build-from-source.md) · [التوثيق](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [مجموعة WeChat](#المجتمع) · &rlm;[Apache-2.0](LICENSE)

## تاريخ النجوم

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="مخطط تاريخ النجوم" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
