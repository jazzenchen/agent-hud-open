<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>AI ajanlarınız için tek çalışma alanı.</strong><br>
  Ekranınızda. Telefonunuzda. Bileğinizde.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Mac için Agent HUD'u indirin" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone ve Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="Agent HUD'u kaynaktan derleyin" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">Web sitesi</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#topluluk">WeChat grubu</a> · <a href="#desteklenen-ajanlar">Desteklenen ajanlar</a> · <a href="docs/README.md">Belgeler</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <strong>Türkçe</strong> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Bir tarayıcı penceresinde, bu bilgisayarın kendi adresinde açılmış Agent HUD sayfası. Solda bilgisayarın oturumları projeye göre gruplanmış, her biri kendi ajanının logosuyla; başka bir oturumdan başlatılan oturum onun altında listelenmiş, ikisinde 1 bekliyor işareti var. Ortada bir Claude Code sohbeti: ödeme testlerini çalıştırma isteği ve Reddet ile İzin ver düğmeleri, yanıt kutusunun altında da model, düşünme ve izin seçenekleri. Sağda Zaman çizelgesi sekmesi: oturumun turları tek bir çizgide, diğer ajanlarla mesajları bu çizgiden dallanıyor, birlikte katlanan dalların yerinde +2 yazıyor. Sol altta her ajanın kotası veya bakiyesi." width="838"><br>
  <sub>Her ajanın oturumları tek sayfada, kendi bilgisayarınızdan sunulur · Örnek veri</sub>
</p>

Ajanlarınız bilgisayarınızda çalışır. Agent HUD onları tek bir yerde toplar: kimin çalıştığını ve kimin beklediğini görün, bir sohbete kaldığınız yerden devam edin, bir sonraki kararı verin. Masanızdayken de, masanızdan ayrıldıktan sonra da.

## Kurulum

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac, with Homebrew
npx @agenthud/install                            # Mac, Windows or Linux, with Node.js
```

Veya [sürümü](https://agenthud.app/mac) indirin. Agent HUD işinize yarıyorsa, vereceğiniz bir yıldız başkalarının da onu bulmasına yardımcı olur.

## Tek çalışma alanı, her tarayıcıda.

**Her oturum, tek bir yerde.** [Sürüm](https://agenthud.app/mac), yukarıdaki sayfayı kendi bilgisayarınızdan sunar. Sayfayı bu bilgisayarda ya da aynı ağdaki bir telefonda, tablette veya başka bir bilgisayarda açın.

- **Kimin beklediğini görün**: projeye göre gruplanmış, ajanının işaretini taşıyan her oturum.
- **Orada onaylayın**: bir araç çağrısına izin verin veya reddedin, bir soruyu yanıtlayın, yanıt yazın ya da yeni bir oturum başlatın.
- **İşi takip edin**: ilerledikçe plan ve ajanın her dosyada neyi değiştirdiği.

## Ekranınızda.

**Ajanlarınız, tek bakışta.** Ekranınızın kenarı kimin hâlâ meşgul olduğunu, kimin işini bitirdiğini ve kimin sizi beklediğini söyler.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Bir MacBook'un çentiğinde Agent HUD turu. Parıltı kırmızı, sarı ve yeşil kota dilimlerinde nefes alır. Üzerine gelmek Claude ve Codex kotalarını, bir DeepSeek bakiyesini, son 24 saatin token'larını ve oturumları gösteren paneli açar; bir tıklama Claude'un kotalarını tüketim hızlarına dönüştürür. Ardından Claude test paketini çalıştırmak için izin ister ve Bir kez izin ver ile yanıtlanır; yanıtı ise Oturuma dön düğmesi sunan Yeni yanıt hatırlatıcısı olarak gelir" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Ekranın sol kenarında Basit mod turu. Beş ajan logosu kota halkalarının içinde yer alır, ardından yüzdeleri ve bir bakiyeyi gösterir. Bir logonun üzerine gelmek o ajanın kotalarını tek satırda yazar ve bir tıklama Claude'un kartını limitleri, tüketim hızları ve 24 saatlik token çubuklarıyla açar. Bir izin isteği Bir kez izin ver ile yanıtlanır, Oturuma dön düğmeli bir Yeni yanıt hatırlatıcısı açılır ve HUD üst kenara sürüklenip geri getirilir" width="380"><br>
  <sub>MacBook çentiğinde Çentik modu · Herhangi bir ekran kenarında Basit mod · Örnek veri</sub>
</p>

- **Parıltı**: en çok kullanılan kotasına göre ajan başına bir renk. Yeşil; %70 kullanımdan itibaren sarı, %90'dan itibaren kırmızı.
- **Üzerine gelme**: sıfırlanma zamanlarıyla kotalar, bakiyeler, son 24 saatin token'ları ve oturumlar.
- **İstekler**: doğrudan HUD üzerinde onaylayın, reddedin veya yanıtlayın, ardından tek tıkla oturuma geri dönün.

## Telefonunuzda.

**Karar gerektiğinde ilerlemeye devam edin.** iPhone'da ilerlemeyi kontrol edin, yanıtları okuyun ve sohbete devam edin. Bir ajan yalnızca sizin karar verebileceğiniz bir noktaya ulaştığında, soruyu orada yanıtlarsınız.

<p align="center">
  <img src="docs/art/phone.png" alt="iPhone'da Agent HUD. Ana Ekran: Claude'un haftalık limiti ve onay bekleyen bir istek. Oturumlar: bugünün token'ları ve projeye göre oturumlar; başka bir oturumdan başlatılan oturum onun altında listelenmiş. Bir oturumun sayfası: Sohbet, Zaman çizelgesi, Görevler ve Değişiklikler sekmeleri ve sohbetin içindeki istek." width="838">
</p>

## Bileğinizde.

**Bileğinizden başlayın, iPhone'da devam edin.** Bileğinizi kaldırın ve bir fikri söyleyin; fikir evdeki Mac'te bir oturuma dönüşür. Yanıt saatinize geri gelir.

<p align="center">
  <img src="docs/art/watch.png" alt="Dört Apple Watch ekranı: yeni bir not kaydı; Bir ajana gönder düğmesiyle notun metni; Claude'a veya Codex'e gönder; Codex yanıtladı olarak işaretlenmiş not." width="838"><br>
  <sub>Apple Watch'a söylenen bir not Mac'te bir Codex oturumuna dönüşür · Evden uzaktayken telefon ve saat için <a href="#agent-hud-remote">Agent HUD Remote</a> gerekir</sub>
</p>

## Ajanlarınızın birbirleriyle konuşmasını sağlayın.

**Sohbete devam edin.** Agent HUD uyumlu bir Claude Code veya Codex oturumunu yönettiğinde bir sonraki tur için modeli ve akıl yürütme düzeyini seçebilirsiniz. Oturumu geri verdiğinizde Agent HUD özgün istemciyi yeniden açmayı dener. Claude Desktop ilk mesajınızı bekliyorsa sıradaki ajan mesajları ilk turun ardından gönderilir.

**Bekleyen mesajlar.** Mesajı aynı oturum için sıraya alabilir, sohbeti görüntüleyebilir veya önceki konuşma geçmişi olmadan yeni bir oturuma gönderebilirsiniz. Göndermeyi iptal etmek Agent HUD’ın tekrar denemesini durdurur. İstemcinin zaten kabul ettiği bir mesaj yine de işlenebilir.

**Ajanlarınız da Agent HUD kullanır.** Yerleşik MCP sunucusu sayesinde Claude Code bir Codex oturumundan bir değişikliği incelemesini isteyip yanıtı geri alabilir ya da yeni bir oturum başlatıp görevi devredebilir.

- **Sohbetin tamamı değil, yalnızca bir mesaj**: yalnızca ajanın yazdığı şey karşıya geçer. Paylaşılan bağlam, projenin kendisidir.
- **Kendi arayüzünüzü oluşturun**: bir ajana HUD'un nasıl görünmesini istediğinizi söyleyin, önizlemeyi görün ve **Kaydet** ile saklayın.

[Ajanların birbirleriyle mesajlaşması](https://agenthud.app/docs/en/mcp/messaging/)

## Desteklenen ajanlar

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD'un desteklediği ajanların logoları tek bir sırada. Üzerlerinden bir dalga geçer: her logo kendi botuna uyanıp çalışır, birkaçı onay istemek için ünlem işaretiyle zıplar ve işleri bittiğinde gülümseyip tekrar logolarına dönüşürler" width="840">
  </picture>
</p>

Takip etmek istediğiniz ajanları kurun ve oturum açın; Agent HUD onları kendisi bulur. Şu dördü her şeyi yapar:

| Ajan | Kota | Canlı durum | Onaylar | Sorular | Yanıtlar | Tek tıkla geri dönüş | Ajan mesajları |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | İsteğe bağlı | İsteğe bağlı | İsteğe bağlı | Uygulama | İsteğe bağlı |
| **DeepSeek&nbsp;Harness** | Bakiye | ✓ | ✓ | ✓ | ✓ | Pencere | ✓ |

**Bilinen sorun: Antigravity.** Yukarıda İsteğe bağlı olarak işaretlenen özellikler varsayılan olarak kapalıdır. Agent HUD, Antigravity ile iki yoldan çalışabilir. Neyi riske attığını okuduktan sonra birini Ayarlar → Ajanlar → Antigravity → Bağlantı yolu bölümünden elle açarsınız; seçim sizindir.

- **`agy`, Antigravity'nin komut satırı (önerilen).** [Google'ın şartları](https://antigravity.google/terms) buna izin verir. Yeni oturum başlatabilir, modelleri listeleyebilir, kotanızı yenileyebilir ve Agent HUD’ın yönettiği CLI oturumlarına yeni mesajlar gönderebilirsiniz. Oturum boşta olsa bile Antigravity Desktop veya IDE ile etkileşim için Language Server açık olmalıdır. `agy`'nin bilinen bir hatası var: 1.5.17'den beri yeni başlatılan bir `agy`, başka bir `agy`'nin yürüttüğü bir sohbeti devralabilir ([antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)); bu da çalışmanızı bozabilir ve kota harcayabilir, bazen de epey fazla. Hatayı 1.5.18 ve 1.5.21'de yeniden ürettik ve dışarıdan önlemenin bir yolunu bulamadık; bu nedenle bu yolu yalnızca başka bir Antigravity CLI oturumu çalışmıyorken kullanmanızı öneririz.
- **Antigravity'nin yerel dil sunucusu.** Yukarıdaki tüm İsteğe bağlı özellikleri, masaüstü uygulamasında da getirir. Google'ın desteği, üçüncü taraf uygulamaların [bu dahili arayüzü asla çağırmaması gerektiğini](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602) söyledi; Google'ın şartları da yalnızca desteklenen arayüzlere izin verir ve bunlara uyulmadığında Antigravity erişiminizi askıya alabileceğini, buna itiraz etmenin de bir yolu olduğunu belirtir. Bunun yerine `agy` öneririz.

Hangi yol açık olursa olsun, hatta hiçbiri açık olmasa da Tek tıkla geri dönüş tam sohbeti değil, Antigravity'yi veya oturumun klasörünü açar ve Agent HUD, Antigravity'nin kayıtlı giriş bilgilerini hiçbir zaman okumaz. Hiçbir yol açık değilken oturumlar, token'lar, canlı durum ve CLI'ın durum satırından gelen kota yine çalışır; durum satırının kurulamadığı Windows'ta kota için yollardan biri gerekir. Daha fazlası: [Google'a sorduğumuz soru](https://github.com/google-antigravity/antigravity-cli/issues/2053) ve [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary><strong>Diğer 25 ajan ve her biriyle neler çalıştığı</strong></summary>

| Ajan | Token'lar ve oturumlar | Kota | Canlı durum | Onaylar | Sorular | Yanıtlar | Tek tıkla geri dönüş | Turlar ve çağrılar | Ajan mesajları |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Bakiye | ✓ | ✓ | ✓ | ✓ | Pencere | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | İsteğe bağlı | İsteğe bağlı | İsteğe bağlı | Uygulama | ✓ | İsteğe bağlı |
| **Gemini&nbsp;Desktop** | Oturumlar | Elle |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Sınırlı |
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
| **TRAE** | Oturumlar | ✓ | ✓ |  |  | ✓ |  |  | Sınırlı |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | Sınırlı |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | Sınırlı |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | Sınırlı |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

macOS’te **Gemini Desktop**, önbellekteki sohbetleri yerel kimlikleriyle listeler ve Gemini’de açar. Yerel görev klasörü olan sohbetler Task olarak gösterilir. Gemini başlıkları ve mesajları şifreler. Kota okuma ve görev izni bildirimleri varsayılan olarak kapalıdır. Agent HUD’da **Ayarlar → Akıllı aracılar → Gemini Desktop** bölümünden açın ve istendiğinde Erişilebilirlik izni verin. Kotayı okumak için İngilizce Gemini arayüzünde **Settings → Usage limits** bölümünü açın ve Agent HUD’da yenileyin. Kod modundaki oturumlar yalnızca Antigravity altında sayılır. Erişilebilirlik açıkken HUD, Gemini penceresinde görünen Task klasör izni isteklerini de bildirir. İsteği Gemini’de onaylayın veya iptal edin.

**Sınırlı** mesajlaşma, bir mesajın yalnızca oturumun turlarından biri bittiğinde içeri girmesi anlamına gelir: boşta olan bir oturum, siz orada başka bir tur başlatana kadar onu almaz.

**Kimi**: Kimi Code uygulaması veya `kimi web` açıkken, boşta olan bir Kimi Code oturumu mesajı hemen alır ve ajanlar yeni Kimi Code oturumları başlatabilir. Bu varsayılan olarak açıktır; durdurmak için Ayarlar → Ajanlar → Kimi Code bölümünde Kimi Code'un KAP sunucusunu kapatın. Agent HUD, [Kimi'nin diğer ajanlar için belgelediği protokol olan KAP'ı](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html) kullanır ve Kimi Code'u hiçbir zaman kendisi başlatmaz. Kapalıyken ya da Kimi Code kapalıyken, mesaj oturumun turlarından biri bittiğinde içeri girer.

Ayrıca: **GLM Coding Plan**, **OpenCode Go**, **MiniMax** ve **Volcengine Ark** plan kotaları. Qoder, Qoder CN ve QoderWork'ü içerir; TRAE, TRAE CN'yi içerir ve Devin, CLI ile Devin Desktop'ı içerir. Codex CLI onayları kancasının Codex içinde güvenilmiş olmasını gerektirir (Codex uygulamasınınki hiçbir şey gerektirmez), DeepSeek Harness onayları ve soruları Agent HUD'un eklentisini gerektirir (Settings → Agents → DeepSeek) ve Copilot'ın onayları ile kotası Settings içinden ayrı ayrı açılır. Qoder, WorkBuddy ve TRAE kotaları, Agent HUD'un kendi penceresinde sağlayıcının sitesinde oturum açtığınızda görünür. TRAE token bildirmez, bu nedenle yalnızca oturumları görünür ve genel kancalarını açtığınızda Agent HUD'un kancalarını çalıştırır. Qoder token'ları ve dolayısıyla turlarını yalnızca kendi anahtarınızdaki bir model için veya `QODER_EXPOSE_TOKEN_USAGE` ayarlıyken kaydeder. Bir terminal bölmesine geri atlama iTerm2 gerektirir ve Cursor bir bulut ajanının sohbetini açar ancak yalnızca yerel bir sohbetin klasörünü açar. DeepSeek Harness'ın tek tıkla geri dönüşü macOS ve Windows'ta oturumun kendisini değil masaüstü uygulamasının penceresini öne getirir; Windows'ta bağlantı şimdiden oturumu adlandırır, Harness desteklediğinde hazır olsun diye. [Ajan mesajları](https://agenthud.app/docs/en/mcp/messaging/) altında Sınırlı olarak işaretlenen bir ajan, mesajı boşta iken değil yalnızca turlarından biri bittiğinde alır ve yeni bir oturumda başlatılamaz; yalnızca etkileşimli bir Qoder CLI oturumu boşta iken alır. OpenCode 2, Qoder CN ve QoderWork ajan mesajlarını göndermeden alır. Factory Droid'in kotası bir Factory API anahtarı gerektirir ve Devin'in kotaları CLI'ının yerel önbelleğinden gelir. Cursor'ın token'ları Cursor 3.27 veya üzeri sürümlerden gelir. Grok Bot'un botları Cursor'ın sunucularında çalışır ve bu sunucular her botun günlük token'larını bildirir; SuperGrok ile birleştirilmiş bir hesap hiç bildirmez, bu nedenle yalnızca oturumları görünür. Grok Bot'un haftalık kotası, Cursor Bot'un hesabına giriş yapmışken aynı sunuculardan, aksi halde yalnızca kullanım sırasında yenilediği Bot'un kendi önbelleğinden gelir. SuperGrok ile birleştirilmiş bir hesabın Cursor ve Grok Bot için tek bir haftalık limiti vardır ve Cursor'ın bloğu bunu Cursor'ın yaptığı gibi gösterir.

</details>

## Token kullanımınızı bilin.

**Kotalar ne kadar kaldığını söyler. Token kullanımı ise nasıl harcandığını gösterir**: hangi ajanlar, modeller ve oturumlar ve bunun zaman içinde nasıl değiştiği.

<p align="center">
  <img src="docs/art/statistics.png" alt="Bir yıllık İstatistikler penceresi: token'lar, API liste fiyatlarındaki değerleri, planların kendini kaç kez amorti ettiği, ısı haritası olarak bir yılın günleri, modele göre yığılmış günlük token'lar ve her ajanın payı." width="838">
</p>

| Boyut | Neleri takip edebilirsiniz |
| --- | --- |
| **Zaman** | Bugün, son 7, 30 veya 90 gün ya da bir yıl. Her token bilgisayarınızda kalır. |
| **Ajanlar&nbsp;ve&nbsp;modeller** | Her ajanın payı, token'ları ve maliyeti ile bunların arkasındaki modeller. |
| **Oturumlar&nbsp;ve&nbsp;turlar** | Bir oturumun token'ları ve bunun alt ajanlara düşen payı, bağlam doluluğu ve önbellek isabetleri. |
| **Maliyet&nbsp;ve&nbsp;planlar** | Liste fiyatı üzerinden bir tahmin ve her planın kullanımının API fiyatlarıyla ne kadar tutacağı. |

## Küçük ayak izi.

**Bir HUD gün boyu çalışır, bu nedenle hafif kalmak deneyimin bir parçasıdır.** İddia değil, gerçek bir Mac'te boştayken ölçüldü:

<!-- Sayılar docs/performance.md belgesinde açıklandığı gibi sürüm derlemelerinden ölçülmüştür. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>yaklaşık %7</h3>tek CPU çekirdeğinin</td>
    <td align="center" width="33%"><h3>yaklaşık 240 MB</h3>bellek</td>
    <td align="center" width="33%"><h3>yaklaşık 0,1 Wh</h3>8 saatlik bir günde</td>
  </tr>
</table>

Tauri 2 ile oluşturuldu: bir Rust çekirdeği, bir React arayüzü ve her sistem için ince bir yerel katman. Bugün macOS ve Windows; önizlemede Linux. [Nasıl ölçüldüğü](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**Nerede olursanız olun ajanlarınız yanınızda.** Aynı ağda ✓ ile işaretli her şey ücretsizdir. Remote bunları kendi iCloud'unuz üzerinden herhangi bir ağa taşır ve ★ ile işaretli olanları ekler.

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| Kotalar, bakiyeler, token istatistikleri ve oturumlar | ✓ | ✓ |
| Sohbetler ve ajanlarınıza mesajlar | ★ | ★ |
| Araç çağrıları, sorular ve planlar | ★ | ★ |
| Yeni bir oturuma dönüşen sesli bir not | ★ | ★ |
| Uyarılar ve Canlı Etkinlikler | ★ | ★ |

<sub>✓ Kullanımı ücretsiz · ★ Abonelik gerektirir</sub>

**Satın alma App Store üzerinden**, iPhone uygulamasının içinde: [Çin anakarası](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [Uluslararası](https://apps.apple.com/us/app/agent-hud/id6812113619)

## Verilerinizi güvende tutun.

- **Bilgisayarınızda okunanlar**: ajanlarınızın halihazırda tuttuğu kayıtlar. Kullanım geçmişi yerel bir veritabanında kalır.
- **Her sağlayıcıdan okunanlar**: ajanın mevcut girişiyle kotalar ve bakiyeler. Hiçbir okuma bir modele mesaj göndermez.
- **Yüklenenler**: bu kaynaktan yapılan bir derlemede hiçbir şey.

Sürümün iPhone ve Apple Watch'unuza ne gönderdiği ve bunun nasıl şifrelendiği: [verileriniz](docs/data.md).

## Topluluk

Sorular, fikirler ve hata bildirimleri [Discord](https://discord.gg/cpTPDgWwXR)'da, [X'te (@Jazzen_Chen)](https://x.com/Jazzen_Chen), WeChat grubunda veya [sorunlarda](https://github.com/jazzenchen/agent-hud-open/issues) memnuniyetle karşılanır.

WeChat grubuna yalnızca davetle katılabilirsiniz.

## Daha fazlası

[Yakında](docs/roadmap.md) · [Sıkça sorulan sorular](docs/common-questions.md) · [Kaynaktan derleme](docs/build-from-source.md) · [Belgeler](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [WeChat grubu](#topluluk) · [Apache-2.0](LICENSE)
