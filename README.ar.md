<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  نسّق عمل وكلاء البرمجة في مساحة واحدة وتابع الجلسات والموافقات والاستهلاك من أجهزتك المختلفة.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#التثبيت"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#التثبيت"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#تطبيقات-الهاتف"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#تطبيقات-الهاتف"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#إضافات-المتصفح"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="نزّل Agent HUD لجهاز Mac" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone و Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="ابنِ Agent HUD من المصدر" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="صفحة Agent HUD في نافذة متصفح على عنوان هذا الحاسوب نفسه. على اليسار، جلسات الحاسوب مجمّعة حسب المشروع، لكل منها شعار وكيلها، وجلسة بدأت من جلسة أخرى مدرجة تحت الجلسة الأصلية، وجلستان عليهما علامة «1 waiting». في الوسط، محادثة Claude Code فيها طلب تشغيل اختبارات إتمام الشراء (checkout) مع زرّي Deny و Allow، وتحت مربع الرد خيارات النموذج والتفكير والصلاحيات. على اليمين، علامة التبويب Timeline: أدوار الجلسة على خط واحد ورسائلها مع وكلاء آخرين متفرعة منه، وتظهر +2 حيث تُطوى فروع أخرى معًا. في أسفل اليسار، حصة كل وكيل أو رصيده." width="838"><br>
  <sub>تطبيق سطح المكتب · جلسات مرتبة حسب المشروع وطلبات تشغيل الأدوات وتسلسل الردود · بيانات تجريبية</sub>
</p>

<p align="center">
  <a href="#التثبيت">التثبيت</a> · <a href="#تعليمات-التثبيت-للوكيل">تعليمات التثبيت للوكيل</a> · <a href="#الوكلاء-المدعومون">الوكلاء المدعومون</a> · <a href="https://agenthud.app">الموقع</a> · <a href="https://agenthud.app/docs/en/">الوثائق</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#المجتمع">مجموعة WeChat</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <strong>العربية</strong>
</p>

## التثبيت

ثبّت Agent HUD على الحاسوب الذي يشغّل الوكلاء. أقرن هاتفك به للاطلاع على الجلسات والاستهلاك.

| المنصة | الحزمة | المتطلبات |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | شريحة Apple `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 أو أحدث |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 أو 11 بمعمارية x64 |
| [إصدار Linux التجريبي](https://agenthud.app/linux) | `.deb` أو `.AppImage` | x86_64 وقد يتطلب AppImage وجود FUSE 2 |
| [iPhone وApple Watch](https://apps.apple.com/app/id6812113619) | App Store | ساعة مقترنة بهاتف iPhone |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | ملف APK موقّع وتحديث يدوي | Android 8.0 أو أحدث |

تفتح روابط سطح المكتب صفحة GitHub Releases. اختر الحزمة من **Assets** وتحقق منها باستخدام `SHA256SUMS` للإصدار نفسه. حزمتا Windows وLinux غير موقّعتين. لإصدار Android Beta صفحة مستقلة.

### التثبيت من سطر الأوامر

على macOS يمكنك استخدام Homebrew.

```sh
brew install --cask jazzenchen/tap/agent-hud
```

عند توفر Node.js 20 أو أحدث، تختار أداة التثبيت الرسمية إصدارًا متوافقًا قد يكون تجريبيًا وتتحقق من الملف قبل تثبيته.

```sh
npx @agenthud/install
```

استخدم مسار تثبيت واحدًا لكل حاسوب. عند التشغيل يسجّل Agent HUD مسار ملفه التنفيذي في خطافات التطبيقات.

### تعليمات التثبيت للوكيل

أعطِ التعليمات الإنجليزية التالية لوكيل برمجة يملك صلاحية العمل على الحاسوب. تشمل تطبيق سطح المكتب وثلاث إضافات لمتصفح Chrome. احذف ما لا تحتاج إليه من القائمة.

<details>
<summary><strong>Install and configure Agent HUD</strong> · اضغط لعرض التعليمات كاملة ونسخها</summary>

```text
Install and configure Agent HUD on this computer. Verify the desktop app,
the coding agents already installed, and the following Chrome extensions:
ChatGPT, Gemini, Meta Muse.

1. Check the OS, CPU architecture, installed versions, and running app path.
   Reuse a working installation and preserve its settings. Avoid duplicate
   copies because the app registers client hooks against its own path.

2. If installation is needed, select the matching desktop asset from
   https://github.com/jazzenchen/agent-hud-open/releases/latest
   Verify its SHA-256 digest against SHA256SUMS from the same release.
   Stop if verification fails. On macOS with Homebrew, you may instead run
   brew install --cask jazzenchen/tap/agent-hud
   Respect OS security controls. Do not bypass an installation warning.

3. Launch Agent HUD. Under Settings > Agents, check client discovery,
   hooks, and MCP integration. Verify that a recent session appears without
   reading or sharing its contents. If Codex requires hook review, show me
   the executable path and let me approve it.

4. For each selected extension, reuse a verified copy or download it from
   the matching repository under https://github.com/jazzenchen/
   ChatGPT    agent-hud-chatgpt-chrome
   Gemini     agent-hud-gemini-chrome
   Meta Muse  agent-hud-muse-chrome
   Keep each repository in a persistent user directory. Show me the
   requested permissions and absolute path to each extension/ folder.
   Guide me through Developer mode > Load unpacked at chrome://extensions.
   Compare each extension ID with its repository documentation before
   enabling it in Settings > Experimental > Custom agents > Agent plugins.
   Reload each site and verify the connection and session. Leave sign-in
   to me. Do not change browser policies or access cookies or credentials.

5. Report the current local network setting. Leave remote access and
   pairing unchanged unless requested. If I request a mobile connection,
   identify the platform and guide me through pairing. Let me verify codes,
   approve devices, and handle any purchases.

6. Report the version, install path, changes, and verification results for
   each integration. Mark blocked or unverified steps explicitly and give
   the exact action needed to finish each one.
```

</details>

[التثبيت والجلسة الأولى](https://agenthud.app/docs/en/getting-started/install/) · [خيارات التثبيت](src/apps/installer/README.md) · [البناء من المصدر](https://agenthud.app/docs/en/developers/build-and-release/)

**المصدر المفتوح** يغطي ترخيص [Apache-2.0](LICENSE) المحرك المحلي وواجهة HUD وخادم MCP [وبروتوكول الشبكة المحلية](https://agenthud.app/docs/en/developers/local-network-protocol/). يتيح إصدار سطح المكتب الموزع أيضًا مساحة العمل عبر الويب وإقران الحواسيب وخدمة Agent HUD Remote.

## Communication

**المراسلة وتفويض المهام بين الوكلاء**

يربط خادم Model Context Protocol ‏(MCP) المدمج جلسات التطبيقات المختلفة. يستطيع الوكيل إرسال مهمة إلى جلسة قائمة أو بدء جلسة في مجلد مسموح به. يعمل المستلم في مجلده بصلاحياته ويرد على الرسالة الأصلية.

<details>
<summary>استدعاءات MCP وحالة التسليم</summary>

| الخطوة | الأداة | الإجراء |
| --- | --- | --- |
| اختيار الجهاز | `list_devices` | استخدم قيمة `device` نفسها في كل الاستدعاءات البعيدة. يمكنك حذفها محليًا. |
| تحديد المشروع | `list_sessions` | اعرض الجلسات والمجلدات المتاحة لبدء جلسات. |
| التفويض | `send_message` / `start_session` | أرسل إلى جلسة قائمة أو جديدة واحتفظ بمعرّف الرسالة. |
| الرد | `reply_message` | اربط النتيجة بمعرّف الرسالة الأصلية. |
| المتابعة | `get_message` | تحقق من الحالة واسترجع الرد. |

للتسليم والتنفيذ والرد حالات مستقلة. قد تبقى المهمة في قائمة الانتظار بعد تسليمها. إذا انتهت المهلة فتحقق من حالة الرسالة قبل إعادة المحاولة.

اضبط طلب الرد وإدراج الرسائل أثناء الجولة ومجلدات الجلسات الجديدة من **Settings → Agents → Messages between agents**.

[التسليم وإشعارات الاستلام](https://agenthud.app/docs/en/mcp/messaging/) · [دليل MCP](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**إقران الأجهزة والوصول عن بُعد**

تبقى الجلسات وملفات المشروع على الحاسوب الذي يشغّل الوكلاء. أبقه مستيقظًا واترك Agent HUD قيد التشغيل.

| طريقة الوصول | الاتصال | الشروط |
| --- | --- | --- |
| مساحة العمل عبر الويب | الشبكة المحلية أو Tailscale | مجانًا بعد منح كل متصفح إذنًا مستقلًا |
| بين حاسوبين | الشبكة المحلية أو Tailscale | بعد الإقران يستطيع الطرفان عرض الجلسات وتفويض المهام مجانًا |
| iPhone وApple Watch | الشبكة نفسها | ملخص الجلسات والاستهلاك مجانًا |
| Android Beta | شبكة محلية موثوقة مشتركة | امسح رمز QR للإقران ومزامنة الجلسات والاستهلاك |
| وسيط Agent HUD أو iCloud | الإنترنت | مقعد Remote لكل حاسوب |

فعّل **Settings → Remote → Allow local network access** للاتصال المباشر. يؤدي تعطيله إلى إيقاف الاتصال المباشر عبر الشبكة المحلية وTailscale وخادم الويب المحلي. يبقى الإقران والاتصال بالوسيط وiCloud متاحًا.

<details>
<summary>السماح لمتصفح</summary>

1. اختر طريقة الاتصال من **Settings → Workbench → Browser → Connect another browser** ثم اضغط **Show link**.
2. افتح الرابط في المتصفح المطلوب أو امسح الرمز بكاميرا الهاتف.
3. قارن الأرقام الستة على الشاشتين. إذا تطابقت فاختر **Allow** على الحاسوب.

تستخدم الصفحة المحلية HTTP. افتحها على شبكة موثوقة فقط. لا تحتاج مساحة العمل إلى إضافة Chrome.

</details>

### إقران حاسوبين

انسخ **Computer link** من **Settings → Remote** والصقه في الحاسوب الآخر واتصل خلال خمس دقائق. يُستخدم الرابط مرة واحدة ولا ينتهي الإقران بانتهاء صلاحيته. أقرن فقط الحواسيب التي تثق بها. يمكنك إزالتها من **Settings → Remote → Devices**.

### تطبيقات الهاتف

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · الجلسات" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · المحادثة" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · إحصاءات الاستخدام" width="32%"><br>
  <sub>iPhone · الجلسات · المحادثة · إحصاءات الاستخدام · بيانات تجريبية</sub>
</p>

**iPhone وApple Watch** يمكن لجهازي Mac وiPhone اللذين يستخدمان حساب Apple نفسه الاتصال تلقائيًا. للإقران اليدوي اختر **Settings → Remote → Connect a phone → Show QR code** على الحاسوب وامسح الرمز بتطبيق Agent HUD على iPhone ثم أكّد على الحاسوب. تتصل الساعة عبر الهاتف المقترن بها. [App Store في بر الصين الرئيسي](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store في الولايات المتحدة](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** تظهر بيانات تجريبية عند التشغيل الأول. على الشبكة المحلية الموثوقة نفسها، افتح **Settings → Connections → Scan to Add a Computer** وامسح رمز إقران الهاتف المعروض على الحاسوب. بعدها تظهر الجلسات والاستهلاك الفعليان ويمكنك إضافة أدوات الشاشة الرئيسية.

### Agent HUD Remote

خصّص مقعد Remote لكل حاسوب. بحسب [التطبيق](#الوكلاء-المدعومون) يمكنك قراءة المحادثات وإرسال الرسائل والبت في الطلبات وتلقي التنبيهات والأنشطة المباشرة على iPhone وApple Watch.

<details>
<summary>تخصيص مقعد واختبار الاتصال الخارجي</summary>

1. اشترك من تطبيق iPhone أو أدخل مفتاح الترخيص في **Settings → Subscription** على الحاسوب.
2. في **Settings → Remote** فعّل **Use a seat for this computer**. على Mac يمكنك اختيار **Use iCloud first**. قد يُستخدم الوسيط للتحديثات المباشرة ونقل الملفات وعند تعذر الاتصال عبر iCloud.
3. انتقل إلى البيانات الخلوية على iPhone وتحقق من أحدث الجلسات ووقت التحديث.

</details>

## Continuity

**نقل التحكم في الجلسة والموافقة من جهاز آخر**

افتح الجلسة نفسها على الحاسوب أو الويب أو الهاتف المصرح له. راجع أمر الاختبار ومجلد العمل على الهاتف قبل الموافقة أو الرفض. يعرض المخطط الزمني على الحاسوب الرسائل وطلبات الأدوات وتعديلات الملفات.

| الإجراء | النتيجة |
| --- | --- |
| تولي التحكم تلقائيًا | عند تفعيل **Settings → Workbench → Auto take over on send** تنتقل إليك جلسات Claude Code وCodex الخاملة أو المعلّقة عندما ترسل رسالة بنفسك. لا تؤدي رسائل الوكلاء إلى ذلك. |
| المتابعة | احتفظ بالسياق واختر النموذج ومستوى الاستدلال للجولة التالية. |
| إعادة التحكم | بعد فترة الخمول المحددة يحرر Agent HUD الجلسة ويحاول إعادة فتحها في التطبيق أو الطرفية الأصلية. |
| إلغاء الإرسال | تتوقف محاولات التسليم اللاحقة. قد يستمر تنفيذ مهمة سبق قبولها. |

تنتظر رسائل الوكلاء في تطبيق Claude لسطح المكتب حتى نهاية الجولة الأولى. يمكن إبقاء الرسائل غير المسلّمة في الانتظار أو تحويلها إلى جلسة جديدة لا ترث سجل المحادثة.

<p align="center">
  <img src="docs/art/watch.png" alt="أربع شاشات على Apple Watch: تسجيل ملاحظة جديدة؛ نص الملاحظة مع الزر Send to an agent؛ Send to Claude or Codex؛ الملاحظة وعليها العبارة Codex has replied." width="838"><br>
  <sub>أملِ مهمة على Apple Watch وأرسلها إلى Codex على Mac ثم تابع على iPhone</sub>
</p>

## Observability

**حالة الجلسات والحصص والتكاليف**

تعرض حافة الشاشة الجلسات النشطة والطلبات والردود. مرّر المؤشر لرؤية حصص الحسابات ومواعيد التجديد والأرصدة واستهلاك الرموز في آخر 24 ساعة. يمكنك الرد على الأسئلة وطلبات الأدوات مباشرة في HUD للتطبيقات المدعومة.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="جولة في Agent HUD عند شق شاشة MacBook (notch). يتنفس التوهج في مقاطع الحصص الحمراء والصفراء والخضراء. يفتح تحريك المؤشر فوقه اللوحة على حصص Claude و Codex، ورصيد DeepSeek، ورموز آخر 24 ساعة، والجلسات، وتحوّل نقرة حصص Claude إلى معدلات الاستنزاف. ثم يطلب Claude تشغيل مجموعة الاختبارات فيُجاب بـ Allow once، ويصل ردّه تذكيرًا بعنوان New reply تعرض بطاقته Return to session" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="جولة في وضع Simple على الحافة اليسرى للشاشة. تستقر شعارات خمسة وكلاء داخل حلقات الحصص، ثم تعرض النسب المئوية ورصيدًا. يكتب تحريك المؤشر فوق شعار حصص ذلك الوكيل في سطر واحد، وتفتح النقرة بطاقة Claude بحدودها ومعدلات استنزافها وأعمدة رموز آخر 24 ساعة. يُجاب عن طلب صلاحية بـ Allow once، ويُفتح تذكير New reply مع Return to session، ثم يُسحب HUD إلى الحافة العليا ويعود" width="380"><br>
  <sub>وضع النتوء في MacBook والوضع العائم عند حافة الشاشة · بيانات تجريبية</sub>
</p>

يتبع لون كل وكيل الحصة الأعلى استهلاكًا بالنسبة المئوية. افتراضيًا يتحول إلى الأصفر عند 70% وإلى الأحمر عند 90%.

### إحصاءات الاستخدام

<p align="center">
  <img src="docs/art/statistics.png" alt="نافذة Statistics على مدى سنة: الرموز، وقيمتها بأسعار القائمة لـ API، وكم مرة غطّت الباقات تكلفتها، وسنة من الأيام على شكل خريطة حرارية، والرموز بحسب اليوم مكدّسة بحسب النموذج، ونسبة كل وكيل." width="838">
</p>

| العرض | المؤشرات |
| --- | --- |
| المدة | اليوم أو آخر 7 أو 30 أو 90 يومًا أو سنة |
| الوكيل والنموذج | مجموع الرموز وحصة الاستخدام والتكلفة التقديرية |
| الجلسات والجولات | رموز الجلسة الرئيسية والوكلاء الفرعيين واستخدام السياق وإصابات ذاكرة التخزين المؤقت |
| الاشتراك | مقارنة رسوم الاشتراك بتكلفة الاستخدام وفق أسعار API المعلنة |

تستند التقديرات إلى الأسعار والسجلات المتاحة. راجع فاتورة المزوّد لمعرفة المبلغ الفعلي.

## Extensibility

**إضافات المتصفح والملحقات المحلية والاشتراك في الأحداث**

### إضافات المتصفح

تتيح إضافات Chrome عبر Native Messaging مزامنة الجلسات وإرسال الرسائل وبدء المحادثات وإيقاف التوليد والعودة إلى علامة التبويب الأصلية. المضيف مدمج ولا يلزم تثبيت جسر Node.js منفصل.

| الإضافة والمصدر | الموقع | معرّف الإضافة |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (بما في ذلك Dot) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>التثبيت والتحقق</summary>

1. اختر **Code → Download ZIP** في كل مستودع وفك الضغط في مجلد دائم.
2. افتح `chrome://extensions` وفعّل **وضع المطوّر** ثم اختر **تحميل إضافة غير مضغوطة**. حدّد مجلد `extension/` الذي يحتوي على `manifest.json` وطابق المعرّفات.
3. اختر **Refresh** في **Agent HUD → Settings → Experimental → Custom agents → Agent plugins** ثم فعّل الملحق.
4. سجّل الدخول وأعد تحميل المحادثة. تأكد من أن الجلسة تفتح علامة التبويب الأصلية. إذا لم تظهر الإضافة فتحقق من ملف Chrome الشخصي.

</details>

### واجهات التطوير

| الواجهة | الاستخدام | المرجع |
| --- | --- | --- |
| ملحقات الوكلاء | إبلاغ حالة الجلسات والجولات وتلقي المهام وإرجاع النتائج. اختبرها دون اتصال باستخدام `npm run mock`. | [مثال Pi](examples/pi-agent/README.md) |
| الأحداث | اختر الأحداث في **Settings → Experimental → Custom plugins** واستقبلها بأمر محلي أو Webhook. | [البروتوكول ومثال السجل](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| أدوات HUD | عدّل التخطيط والمكونات وعرض الاستخدام عبر MCP ثم عاين التغييرات واحفظها. | [وثائق MCP](https://agenthud.app/docs/en/mcp/) |

## الوكلاء المدعومون

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="شعارات الوكلاء الذين يدعمهم Agent HUD، في صف واحد. تمر موجة عبرها: يتحول كل شعار إلى الروبوت (bot) الخاص به ويعمل، ويقفز قليل منها مع علامة تعجب لطلب الموافقة، ثم تبتسم عند الانتهاء وتعود شعارات" width="840">
  </picture>
</p>

يكتشف Agent HUD التطبيقات المثبتة تلقائيًا. فيما يلي أبرزها. يعرض الجدول الكامل بقية التطبيقات وقيودها.

| الوكيل | الحصة | الحالة المباشرة | الموافقات | الأسئلة | الردود | العودة بنقرة واحدة | رسائل الوكلاء |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | اختيارية | اختيارية | اختيارية | التطبيق | اختيارية |
| **DeepSeek&nbsp;Harness** | الرصيد | ✓ | ✓ | ✓ | ✓ | النافذة | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>اتصال Antigravity والأذونات</summary>

يستخدم Agent HUD أداة `agy` لجلسات سطر الأوامر التي يبدأها. في **Settings → Agents → Antigravity**، راجع إذن المراسلة للوكلاء الآخرين وخيار خادم اللغة المحلي كلًّا على حدة.

- **سطر أوامر Antigravity، وهو `agy` (موصى به).** [شروط Google](https://antigravity.google/terms) تسمح به. يمكنك بدء جلسة، وعرض النماذج، وتحديث حصتك، وإرسال متابعات إلى جلسات CLI التي يديرها Agent HUD. ويتطلب التفاعل مع Antigravity Desktop أو IDE وجود خادم اللغة (language server)، حتى حين تكون المحادثة خاملة. قد [تؤثر الإصدارات القديمة من `agy` في جلسة جارية](https://github.com/google-antigravity/antigravity-cli/issues/1884) وتستهلك حصة إضافية. يحفظ Agent HUD جلساته في مجلد منفصل. [نتائج اختبار الإصدارين 1.5.22 و1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **خادم اللغة المحلي في Antigravity.** يوفّر كل الميزات الاختيارية أعلاه، في تطبيق سطح المكتب أيضًا. قال دعم Google إن تطبيقات الأطراف الثالثة [يجب ألا تستدعي هذه الواجهة الداخلية أبدًا](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)، وإن شروط Google لا تسمح إلا بالواجهات المدعومة وتنص على أن Google قد تعلّق وصولك إلى Antigravity عند مخالفتها، مع إتاحة طريقة للاستئناف. نوصي باستخدام `agy` بدلًا من ذلك.

مع أي من المسارين أو بدونهما، تفتح العودة بنقرة واحدة تطبيق Antigravity أو مجلد الجلسة، لا المحادثة نفسها بالضبط، ولا يقرأ Agent HUD أبدًا تسجيل الدخول المحفوظ في Antigravity. وبدون تفعيل أي مسار، تظل الجلسات والرموز والحالة المباشرة والحصة من سطر الحالة في CLI تعمل. للمزيد: [سؤالنا إلى Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) و [&lrm;#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>جدول التوافق الكامل وقيود التطبيقات</summary>

| الوكيل | الرموز والجلسات | الحصة | الحالة المباشرة | الموافقات | الأسئلة | الردود | العودة بنقرة واحدة | الأدوار والاستدعاءات | رسائل الوكلاء |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | الرصيد | ✓ | ✓ | ✓ | ✓ | النافذة | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | اختيارية | اختيارية | اختيارية | التطبيق | ✓ | اختيارية |
| **Gemini&nbsp;Desktop** | الجلسات | يدوية |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | محدودة |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | المشروع | محدودة | [macOS](docs/grok.md#agents-window) |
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

**قيود التسليم**

الوكيل المعلَّم بـ«محدودة» ضمن [رسائل الوكلاء](https://agenthud.app/docs/en/mcp/messaging/) لا يتلقى رسالة إلا حين ينتهي أحد أدواره، لا وهو خامل، ولا يمكن بدؤه في جلسة جديدة؛ ولا تتلقى الرسالة وهي خاملة إلا جلسة Qoder CLI تفاعلية. يستقبل OpenCode 2 و Qoder CN و QoderWork رسائل الوكلاء ولا يرسلها.

**إعداد التطبيقات**

| التطبيق | المتطلبات والقيود |
| --- | --- |
| Codex | راجع مسار التثبيت وامنح الثقة للخطاف في Codex CLI لمعالجة الموافقات. |
| DeepSeek Harness | ثبّت الملحق في **Settings → Agents → DeepSeek** للموافقات والأسئلة. في macOS وWindows تظهر النافذة الحالية في المقدمة. |
| Gemini Desktop | يعرض Gemini Desktop على macOS المحادثات المخزّنة مؤقتًا بحسب المعرّف المحلي (local ID) ويفتحها في Gemini. ويُعرَّف Task بمجلد مهمة محلي. ويشفّر Gemini العناوين والرسائل. يشارك وضع Code جلسات Antigravity، وتُحتسب مرة واحدة ضمن Antigravity. |
| Kimi Code | ما دام تطبيق Kimi Code أو `kimi web` مفتوحًا، تتلقى جلسة Kimi Code الخاملة الرسالة فورًا، ويمكن للوكلاء بدء جلسات Kimi Code جديدة. هذا مفعّل افتراضيًا؛ ولإيقافه، أوقف خادم KAP الخاص بـ Kimi Code من Settings → Agents → Kimi Code. يستخدم Agent HUD [KAP، البروتوكول الذي يوثّقه Kimi للوكلاء الآخرين](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html)، ولا يشغّل Kimi Code بنفسه أبدًا. ومع إيقافه، أو مع إغلاق Kimi Code، تدخل الرسالة حين ينتهي أحد أدوار الجلسة. |
| GitHub Copilot CLI | فعّل الموافقات والاستعلام عن الحصة كلًا على حدة. |
| Cursor | تأتي رموز Cursor من Cursor 3.27 أو إصدار أحدث. وتتطلب العودة إلى جزء في الطرفية (terminal pane) برنامج iTerm2، ويفتح Cursor محادثة الوكيل السحابي لكنه يفتح مجلد المحادثة المحلية فقط. |
| Grok Build | على macOS، افتح Grok Build لبدء محادثة نصية أو متابعتها في Agent HUD. قد لا تظهر المحادثات الجديدة في الشريط الجانبي لنافذة Agents Window الكلاسيكية. |
| Qoder, WorkBuddy, TRAE | تظهر حصص Qoder و WorkBuddy و TRAE بعد تسجيل الدخول إلى موقع المزوّد في نافذة Agent HUD نفسها. لا يبلّغ TRAE عن أي رموز، لذا تظهر جلساته فقط، ويشغّل خطّافات Agent HUD متى فعّلت خطّافاته العامة. يسجّل Qoder الرموز، وبالتالي أدواره، فقط لنموذج يعمل بمفتاحك الخاص أو عند تعيين `QODER_EXPOSE_TOKEN_USAGE`. |
| Factory Droid, Devin | تحتاج حصة Factory Droid إلى مفتاح Factory API، وتأتي حصص Devin من ذاكرة التخزين المؤقت المحلية في CLI الخاص به. |
| Grok Bot | تعمل روبوتات (bots) Grok Bot على خوادم Cursor، التي تبلّغ عن الرموز اليومية لكل روبوت؛ أما الحساب المدمج في SuperGrok فلا يبلّغ عن أي منها، لذا تظهر جلساته فقط. تأتي حصة Grok Bot الأسبوعية من الخوادم نفسها حين يكون Cursor مسجّلًا الدخول إلى حساب Bot، وإلا فمن ذاكرة التخزين المؤقت الخاصة بـ Bot، التي لا يحدّثها إلا أثناء الاستخدام. للحساب المدمج في SuperGrok حد أسبوعي واحد لـ Cursor و Grok Bot، ويعرضه قسم Cursor كما يعرضه Cursor. |

الخيار **Quota and Task approval alerts** معطّل افتراضيًا. فعّله في Agent HUD ضمن **Settings → Agents → Gemini Desktop** وامنح صلاحية Accessibility عند الطلب. لقراءة الحصة، افتح **Settings → Usage limits** في واجهة Gemini الإنجليزية ثم حدّث في Agent HUD. وعند تفعيل Accessibility، ينبّهك HUD أيضًا إلى بطاقات صلاحيات مجلد Task الظاهرة في Gemini. وافق أو ألغِ في Gemini.

أيضًا: حصص باقات **GLM Coding Plan** و **OpenCode Go** و **MiniMax** و **Volcengine Ark**. يتضمن Qoder كلًا من Qoder CN و QoderWork، ويتضمن TRAE المنتج TRAE CN، ويتضمن Devin واجهة سطر الأوامر (CLI) و Devin Desktop.

</details>

## المجتمع

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [دليل المساهمة](CONTRIBUTING.md)

أرفق نظام التشغيل وإصدار التطبيق والعميل وخطوات إعادة المشكلة. احذف المفاتيح ورموز الإقران والمحادثات الخاصة من الصور والسجلات.

### مجموعة WeChat · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="مجموعة WeChat · QR" width="232"></p>

الرمز صالح حتى 7 يناير 2027 بتوقيت بكين. استخدم Discord إذا انتهت صلاحيته أو امتلأت المجموعة.

[خريطة الطريق](https://agenthud.app/docs/en/help/coming-soon/) · [الأسئلة الشائعة](https://agenthud.app/docs/en/help/compare/) · [وثائق التطوير](https://agenthud.app/docs/en/developers/architecture/) · [وسوم الإصدارات](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### سجل النجوم

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
