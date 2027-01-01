<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  Kodlama ajanlarınızı tek bir çalışma alanında yönetin. Oturumları, onayları ve kullanımı farklı cihazlardan takip edin.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#kurulum"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#kurulum"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#mobil-uygulamalar"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#mobil-uygulamalar"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#tarayıcı-uzantıları"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Mac için Agent HUD'u indirin" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone ve Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="Agent HUD'u kaynaktan derleyin" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Bir tarayıcı penceresinde, bu bilgisayarın kendi adresinde açılmış Agent HUD sayfası. Solda bilgisayarın oturumları projeye göre gruplanmış, her biri kendi ajanının logosuyla; başka bir oturumdan başlatılan oturum onun altında listelenmiş, ikisinde 1 bekliyor işareti var. Ortada bir Claude Code sohbeti: ödeme testlerini çalıştırma isteği ve Reddet ile İzin ver düğmeleri, yanıt kutusunun altında da model, düşünme ve izin seçenekleri. Sağda Zaman çizelgesi sekmesi: oturumun turları tek bir çizgide, diğer ajanlarla mesajları bu çizgiden dallanıyor, birlikte katlanan dalların yerinde +2 yazıyor. Sol altta her ajanın kotası veya bakiyesi." width="838"><br>
  <sub>Masaüstü sürümü · Projeye göre oturumlar, araç izinleri ve yanıtların zaman çizelgesi · Örnek veriler</sub>
</p>

<p align="center">
  <a href="#kurulum">Kurulum</a> · <a href="#kurulum-istemi">Kurulum istemi</a> · <a href="#desteklenen-ajanlar">Desteklenen ajanlar</a> · <a href="https://agenthud.app">Web sitesi</a> · <a href="https://agenthud.app/docs/en/">Belgeler</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#topluluk">WeChat grubu</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <strong>Türkçe</strong> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## Kurulum

Agent HUD’ı ajanların çalıştığı bilgisayara kurun. Oturumları ve kullanımı görüntülemek için telefonunuzu eşleyin.

| Platform | Paket | Gereksinimler |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Apple çip `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 veya üstü |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 veya 11, x64 |
| [Linux önizlemesi](https://agenthud.app/linux) | `.deb` veya `.AppImage` | x86_64. AppImage için FUSE 2 gerekebilir. |
| [iPhone ve Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Saat iPhone ile eşlenmiş olmalı |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | İmzalı APK, elle güncelleme | Android 8.0 veya üstü |

Masaüstü bağlantıları GitHub Releases sayfasını açar. Paketi **Assets** altında seçin ve aynı sürümün `SHA256SUMS` dosyasıyla doğrulayın. Windows ve Linux paketleri imzasızdır. Android Beta ayrı bir ön sürüm olarak sunulur.

### Komut satırından kurulum

macOS’te Homebrew kullanabilirsiniz.

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Node.js 20 veya üstünde resmi yükleyici uygun sürümü seçer ve kurulumdan önce dosyayı doğrular. Seçilen sürüm beta olabilir.

```sh
npx @agenthud/install
```

Her bilgisayarda tek kurulum yolu kullanın. Agent HUD açılırken kendi çalıştırılabilir dosyasının yolunu istemci kancalarına kaydeder.

### Kurulum istemi

Aşağıdaki İngilizce istemi bilgisayarınıza erişebilen bir kodlama ajanına verin. İstem masaüstü uygulamasını ve üç Chrome uzantısını kapsar. İstemediğiniz uzantıları listeden çıkarabilirsiniz.

<details>
<summary><strong>Install and configure Agent HUD</strong> · Tam metni kopyalamak için açın</summary>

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

[İlk kurulum](https://agenthud.app/docs/en/getting-started/install/) · [Yükleyici seçenekleri](src/apps/installer/README.md) · [Kaynaktan derleme](https://agenthud.app/docs/en/developers/build-and-release/)

**Açık kaynak** · Yerel motor, masaüstü HUD’ı, MCP sunucusu ve [LAN](https://agenthud.app/docs/en/developers/local-network-protocol/) protokolü [Apache-2.0](LICENSE) lisansı kapsamındadır. Dağıtılan masaüstü sürümü ayrıca web çalışma alanını, bilgisayar eşlemeyi ve Agent HUD Remote’u içerir.

## Communication

**Ajanlar arası iletişim ve görev devri**

Yerleşik Model Context Protocol (MCP) sunucusu farklı istemcilerin oturumlarını birbirine bağlar. Bir ajan mevcut oturuma görev gönderebilir veya izinli klasörde yeni oturum açabilir. Alıcı kendi dizininde kendi izinleriyle çalışıp ilk mesaja yanıt verir.

<details>
<summary>MCP çağrıları ve teslim durumu</summary>

| Adım | Araç | İşlem |
| --- | --- | --- |
| Bilgisayar seçimi | `list_devices` | Sonraki uzak çağrılarda aynı `device` değerini kullanın. Yerel çağrılarda isteğe bağlıdır. |
| Proje arama | `list_sessions` | Oturumları ve izinli başlangıç klasörlerini listeleyin. |
| Görev devri | `send_message` / `start_session` | Mevcut veya yeni oturuma gönderin ve mesaj kimliğini saklayın. |
| Yanıt | `reply_message` | Sonucu ilk mesajın kimliğiyle ilişkilendirin. |
| Sonuç | `get_message` | Durumu ve yanıtı alın. |

Teslim, yürütme ve yanıt ayrı aşamalardır. Teslim edilen görev hâlâ sırada olabilir. Zaman aşımında tekrar denemeden önce ilk mesajın durumuna bakın.

**Ayarlar → Ajanlar → Ajanlar arası mesajlar** bölümünde yanıt isteğini, devam eden tura mesaj ekleme biçimini ve yeni oturum klasörlerini ayarlayın.

[Teslim ve alındı bilgisi](https://agenthud.app/docs/en/mcp/messaging/) · [MCP kılavuzu](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**Cihaz eşleme ve uzaktan erişim**

Oturumlar ve dosyalar ajanların çalıştığı bilgisayarda kalır. Bu bilgisayarı uykuya geçirmeyin ve Agent HUD’ı açık tutun.

| Erişim | Bağlantı | Koşullar |
| --- | --- | --- |
| Web çalışma alanı | LAN veya Tailscale | Ücretsiz. Her tarayıcıyı ayrı yetkilendirin. |
| İki bilgisayar | LAN veya Tailscale | Eşleme sonrası karşılıklı oturum görüntüleme ve görev devri ücretsiz |
| iPhone ve Apple Watch | Aynı ağ | Kullanım ve oturum özeti ücretsiz |
| Android Beta | Aynı güvenilir LAN | QR koduyla eşleme, kullanım ve oturum eşitleme |
| Agent HUD aktarıcısı veya iCloud | İnternet | Bilgisayar başına bir Remote hakkı |

Doğrudan bağlantı için **Ayarlar → Uzak → Allow local network access** seçeneğini açın. Kapatırsanız LAN ve Tailscale bağlantılarıyla yerel web sunucusu durur. Eşlemeler, iCloud ve aktarıcı etkilenmez.

<details>
<summary>Tarayıcıya izin verme</summary>

1. **Ayarlar → Workbench → Browser → Connect another browser** bölümünde bağlantı türünü seçip **Show link** düğmesine basın.
2. Bağlantıyı hedef tarayıcıda açın veya kodu telefon kamerasıyla tarayın.
3. İki ekrandaki altı rakam aynıysa bilgisayarda **İzin ver** seçeneğini kullanın.

Yerel sayfa HTTP kullanır. Yalnızca güvenilir ağlarda açın. Web çalışma alanı Chrome uzantısı gerektirmez.

</details>

### İki bilgisayarı eşleme

**Ayarlar → Uzak** bölümünden **Computer link** bağlantısını kopyalayın, beş dakika içinde diğer bilgisayara yapıştırıp bağlanın. Tek kullanımlık bağlantının süresi dolsa da eşleme korunur. Yalnızca güvendiğiniz bilgisayarları eşleyin. Cihazları **Ayarlar → Uzak → Cihazlar** bölümünden kaldırabilirsiniz.

### Mobil uygulamalar

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · Oturumlar" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · Sohbet" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · Kullanım istatistikleri" width="32%"><br>
  <sub>iPhone · Oturumlar · Sohbet · Kullanım istatistikleri · Örnek veriler</sub>
</p>

**iPhone ve Apple Watch** Aynı Apple Hesabını kullanan Mac ve iPhone otomatik bağlanabilir. Elle eşlemek için bilgisayarda **Ayarlar → Uzak → Connect a phone → Show QR code** seçeneğini açın, iPhone’daki Agent HUD ile kodu tarayıp bilgisayarda onaylayın. Apple Watch eşlenmiş iPhone üzerinden bağlanır. [App Store (Çin ana karası)](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store (ABD)](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** İlk açılışta örnek veriler gösterilir. Aynı güvenilir LAN üzerinde **Settings → Connections → Scan to Add a Computer** seçeneğiyle bilgisayardaki eşleme kodunu tarayın. Uygulama gerçek oturum ve kullanım verilerine geçer. Ana ekran araç takımlarını da kullanabilirsiniz.

### Agent HUD Remote

Remote hakkı bilgisayara atanır. [İstemciye](#desteklenen-ajanlar) bağlı olarak iPhone ve Apple Watch üzerinden sohbetleri okuyabilir, mesaj gönderebilir, istekleri onaylayabilir, bildirim ve Canlı Etkinlik alabilirsiniz.

<details>
<summary>Kullanım hakkı atama ve erişimi sınama</summary>

1. iPhone’dan abone olun veya bilgisayarda **Ayarlar → Subscription** bölümüne lisans anahtarını girin.
2. **Ayarlar → Uzak** bölümünde **Use a seat for this computer** seçeneğini açın. Mac’te **Use iCloud first** seçilebilir. Canlı güncellemelerde, dosya aktarımında ve iCloud kullanılamadığında aktarıcı devreye girebilir.
3. iPhone’da hücresel veriye geçip son oturumları ve güncelleme saatini kontrol edin.

</details>

## Continuity

**Oturumu devralma, geri verme ve onaylar**

Aynı oturumu masaüstünde, web’de veya yetkili telefonda açın. Test komutunu ve çalışma dizinini telefonda inceleyip isteği kabul veya reddedin. Bilgisayardaki zaman çizelgesinde mesajları, araç isteklerini ve dosya değişikliklerini izleyebilirsiniz.

| İşlem | Davranış |
| --- | --- |
| Otomatik devralma | **Ayarlar → Workbench → Auto take over on send** açıkken gönderdiğiniz mesaj boşta veya uykuda olan Claude Code ve Codex oturumlarını devralır. Ajanlar arası mesajlar bunu tetiklemez. |
| Devam | Bağlam korunur. Sonraki tur için model ve akıl yürütme düzeyi seçilebilir. |
| Otomatik iade | Ayarlanan boşta kalma süresi sonunda Agent HUD oturumu bırakır ve asıl uygulama ya da terminalde açmayı dener. |
| Gönderimi iptal | Sonraki denemeler durur. Alınmış görev yine de yürütülebilir. |

Claude masaüstü uygulamasında diğer ajanlardan gelen mesajlar ilk turun bitmesini bekler. Teslim edilemeyen mesajları kuyrukta bırakabilir veya geçmişi devralmayan yeni oturuma aktarabilirsiniz.

<p align="center">
  <img src="docs/art/watch.png" alt="Dört Apple Watch ekranı: yeni bir not kaydı; Bir ajana gönder düğmesiyle notun metni; Claude'a veya Codex'e gönder; Codex yanıtladı olarak işaretlenmiş not." width="838"><br>
  <sub>Apple Watch’a görevi söyleyin, Mac’teki Codex’e gönderin ve iPhone’da devam edin</sub>
</p>

## Observability

**Oturum durumu, kotalar ve maliyetler**

Ekran kenarında çalışan oturumlar, onaylar ve yanıtlar görünür. İmleci üzerine getirerek kotaları, sıfırlama saatlerini, bakiyeleri ve son 24 saatin token kullanımını inceleyin. Desteklenen istemcilerde araç isteklerini ve soruları HUD’dan yanıtlayın.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Bir MacBook'un çentiğinde Agent HUD turu. Parıltı kırmızı, sarı ve yeşil kota dilimlerinde nefes alır. Üzerine gelmek Claude ve Codex kotalarını, bir DeepSeek bakiyesini, son 24 saatin token'larını ve oturumları gösteren paneli açar; bir tıklama Claude'un kotalarını tüketim hızlarına dönüştürür. Ardından Claude test paketini çalıştırmak için izin ister ve Bir kez izin ver ile yanıtlanır; yanıtı ise Oturuma dön düğmesi sunan Yeni yanıt hatırlatıcısı olarak gelir" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Ekranın sol kenarında Basit mod turu. Beş ajan logosu kota halkalarının içinde yer alır, ardından yüzdeleri ve bir bakiyeyi gösterir. Bir logonun üzerine gelmek o ajanın kotalarını tek satırda yazar ve bir tıklama Claude'un kartını limitleri, tüketim hızları ve 24 saatlik token çubuklarıyla açar. Bir izin isteği Bir kez izin ver ile yanıtlanır, Oturuma dön düğmeli bir Yeni yanıt hatırlatıcısı açılır ve HUD üst kenara sürüklenip geri getirilir" width="380"><br>
  <sub>MacBook çentiği ve ekran kenarında yüzen HUD · Örnek veriler</sub>
</p>

Her ajanın rengi en yüksek kullanım oranına sahip kotayı izler. Varsayılan olarak %70’te sarıya, %90’da kırmızıya döner.

### Kullanım istatistikleri

<p align="center">
  <img src="docs/art/statistics.png" alt="Bir yıllık İstatistikler penceresi: token'lar, API liste fiyatlarındaki değerleri, planların kendini kaç kez amorti ettiği, ısı haritası olarak bir yılın günleri, modele göre yığılmış günlük token'lar ve her ajanın payı." width="838">
</p>

| Görünüm | Ölçümler |
| --- | --- |
| Dönem | Bugün, son 7, 30 veya 90 gün ya da son yıl |
| Ajan ve model | Token toplamı, payı ve tahmini maliyet |
| Oturumlar ve turlar | Ana oturum ve alt ajan tokenları, bağlam kullanımı ve önbellek isabetleri |
| Abonelik | API liste fiyatlarıyla hesaplanan maliyet ve abonelik ücretinin karşılaştırması |

Tahminler mevcut fiyat ve kullanım kayıtlarına dayanır. Gerçek tutar için sağlayıcınızın faturasına bakın.

## Extensibility

**Uzantılar, yerel eklentiler ve olay abonelikleri**

### Tarayıcı uzantıları

Chrome Native Messaging ile web oturumlarını eşitleyin, mesaj gönderin, sohbet başlatın, üretimi durdurun ve asıl sekmeye dönün. Yerleşik ana bilgisayar sayesinde ayrıca Node.js köprüsü gerekmez.

| Uzantı ve kaynak | Site | Chrome uzantı kimliği |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (Dot dahil) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>Kurulum ve doğrulama</summary>

1. Her depoda **Code → Download ZIP** ile indirin ve dosyaları kalıcı bir klasöre çıkarın.
2. `chrome://extensions` üzerinde **Geliştirici modu**nu açın. **Paketlenmemiş öğe yükle** ile `manifest.json` içeren `extension/` klasörünü seçin. Kimlikleri karşılaştırın.
3. **Agent HUD → Ayarlar → Deneysel → Özel ajanlar → Agent plugins** altında **Yenile** düğmesine basıp eklentiyi etkinleştirin.
4. Sitede oturum açıp sohbeti yenileyin. Çalışma alanından doğru sekmeye dönebildiğinizi kontrol edin. Uzantı görünmüyorsa Chrome profilini inceleyin.

</details>

### Geliştirici arayüzleri

| Arayüz | İşlev | Kaynak |
| --- | --- | --- |
| Ajan eklentileri | Oturum ve tur durumunu bildirir, görev alıp sonuç döndürür. Çevrimdışı test için `npm run mock` çalıştırın. | [Pi örneği](examples/pi-agent/README.md) |
| Olaylar | **Ayarlar → Deneysel → Özel eklentiler** altında seçilen olayları yerel komut veya webhook ile alın. | [Protokol ve kayıt örneği](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| HUD araçları | MCP ile düzeni, bileşenleri ve kullanım görünümlerini değiştirin. Önizleyip kaydedin. | [MCP belgeleri](https://agenthud.app/docs/en/mcp/) |

## Desteklenen ajanlar

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD'un desteklediği ajanların logoları tek bir sırada. Üzerlerinden bir dalga geçer: her logo kendi botuna uyanıp çalışır, birkaçı onay istemek için ünlem işaretiyle zıplar ve işleri bittiğinde gülümseyip tekrar logolarına dönüşürler" width="840">
  </picture>
</p>

Agent HUD yüklü istemcileri otomatik algılar. Öne çıkanlar aşağıda, tüm istemciler ve sınırları ayrıntılı tablodadır.

| Ajan | Kota | Canlı durum | Onaylar | Sorular | Yanıtlar | Tek tıkla geri dönüş | Ajan mesajları |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | İsteğe bağlı | İsteğe bağlı | İsteğe bağlı | Uygulama | İsteğe bağlı |
| **DeepSeek&nbsp;Harness** | Bakiye | ✓ | ✓ | ✓ | ✓ | Pencere | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Antigravity bağlantıları ve izinleri</summary>

Agent HUD kendi komut satırı oturumları için `agy` kullanır. **Ayarlar → Ajanlar → Antigravity** bölümünde diğer ajanlardan gelen mesajların ve yerel dil sunucusunun izinlerini ayrı ayrı inceleyebilirsiniz.

- **`agy`, Antigravity'nin komut satırı (önerilen).** [Google'ın şartları](https://antigravity.google/terms) buna izin verir. Yeni oturum başlatabilir, modelleri listeleyebilir, kotanızı yenileyebilir ve Agent HUD’ın yönettiği CLI oturumlarına yeni mesajlar gönderebilirsiniz. Oturum boşta olsa bile Antigravity Desktop veya IDE ile etkileşim için Language Server açık olmalıdır. Eski `agy` sürümleri [devam eden bir oturumu etkileyebilir](https://github.com/google-antigravity/antigravity-cli/issues/1884) ve fazladan kota tüketebilir. Agent HUD kendi oturumlarını ayrı bir klasörde tutar. [1.5.22 ve 1.6.5 test sonuçları](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **Antigravity'nin yerel dil sunucusu.** Yukarıdaki tüm İsteğe bağlı özellikleri, masaüstü uygulamasında da getirir. Google'ın desteği, üçüncü taraf uygulamaların [bu dahili arayüzü asla çağırmaması gerektiğini](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602) söyledi; Google'ın şartları da yalnızca desteklenen arayüzlere izin verir ve bunlara uyulmadığında Antigravity erişiminizi askıya alabileceğini, buna itiraz etmenin de bir yolu olduğunu belirtir. Bunun yerine `agy` öneririz.

Hangi yol açık olursa olsun, hatta hiçbiri açık olmasa da Tek tıkla geri dönüş tam sohbeti değil, Antigravity'yi veya oturumun klasörünü açar ve Agent HUD, Antigravity'nin kayıtlı giriş bilgilerini hiçbir zaman okumaz. Hiçbir yol açık değilken oturumlar, token'lar, canlı durum ve CLI'ın durum satırından gelen kota yine çalışır. Daha fazlası: [Google'a sorduğumuz soru](https://github.com/google-antigravity/antigravity-cli/issues/2053) ve [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>Tam destek tablosu ve kısıtlamalar</summary>

| Ajan | Token'lar ve oturumlar | Kota | Canlı durum | Onaylar | Sorular | Yanıtlar | Tek tıkla geri dönüş | Turlar ve çağrılar | Ajan mesajları |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Bakiye | ✓ | ✓ | ✓ | ✓ | Pencere | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | İsteğe bağlı | İsteğe bağlı | İsteğe bağlı | Uygulama | ✓ | İsteğe bağlı |
| **Gemini&nbsp;Desktop** | Oturumlar | Elle |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Sınırlı |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | Proje | Sınırlı | [macOS](docs/grok.md#agents-window) |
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

**Teslim kısıtlamaları**

[Ajan mesajları](https://agenthud.app/docs/en/mcp/messaging/) altında Sınırlı olarak işaretlenen bir ajan, mesajı boşta iken değil yalnızca turlarından biri bittiğinde alır ve yeni bir oturumda başlatılamaz; yalnızca etkileşimli bir Qoder CLI oturumu boşta iken alır. OpenCode 2, Qoder CN ve QoderWork ajan mesajlarını göndermeden alır.

**İstemci ayarları**

| İstemci | Gereksinimler ve sınırlar |
| --- | --- |
| Codex | Codex CLI onayları için kurulum yolunu kontrol edip kancaya güvenin. |
| DeepSeek Harness | Onaylar ve sorular için **Ayarlar → Ajanlar → DeepSeek** altında eklentiyi kurun. macOS ve Windows’ta mevcut pencere öne gelir. |
| Gemini Desktop | macOS’te **Gemini Desktop**, önbellekteki sohbetleri yerel kimlikleriyle listeler ve Gemini’de açar. Yerel görev klasörü olan sohbetler Task olarak gösterilir. Gemini başlıkları ve mesajları şifreler. Kod modundaki oturumlar yalnızca Antigravity altında sayılır. |
| Kimi Code | Kimi Code uygulaması veya `kimi web` açıkken, boşta olan bir Kimi Code oturumu mesajı hemen alır ve ajanlar yeni Kimi Code oturumları başlatabilir. Bu varsayılan olarak açıktır; durdurmak için Ayarlar → Ajanlar → Kimi Code bölümünde Kimi Code'un KAP sunucusunu kapatın. Agent HUD, [Kimi'nin diğer ajanlar için belgelediği protokol olan KAP'ı](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html) kullanır ve Kimi Code'u hiçbir zaman kendisi başlatmaz. Kapalıyken ya da Kimi Code kapalıyken, mesaj oturumun turlarından biri bittiğinde içeri girer. |
| GitHub Copilot CLI | Onayları ve kota sorgusunu ayrı ayrı etkinleştirin. |
| Cursor | Cursor'ın token'ları Cursor 3.27 veya üzeri sürümlerden gelir. Bir terminal bölmesine geri atlama iTerm2 gerektirir ve Cursor bir bulut ajanının sohbetini açar ancak yalnızca yerel bir sohbetin klasörünü açar. |
| Grok Build | macOS’ta Agent HUD üzerinden yazılı bir sohbet başlatmak veya sürdürmek için Grok Build’i açın. Klasik Agents Window kenar çubuğu yeni sohbetleri göstermeyebilir. |
| Qoder, WorkBuddy, TRAE | Qoder, WorkBuddy ve TRAE kotaları, Agent HUD'un kendi penceresinde sağlayıcının sitesinde oturum açtığınızda görünür. TRAE token bildirmez, bu nedenle yalnızca oturumları görünür ve genel kancalarını açtığınızda Agent HUD'un kancalarını çalıştırır. Qoder token'ları ve dolayısıyla turlarını yalnızca kendi anahtarınızdaki bir model için veya `QODER_EXPOSE_TOKEN_USAGE` ayarlıyken kaydeder. |
| Factory Droid, Devin | Factory Droid'in kotası bir Factory API anahtarı gerektirir ve Devin'in kotaları CLI'ının yerel önbelleğinden gelir. |
| Grok Bot | Grok Bot'un botları Cursor'ın sunucularında çalışır ve bu sunucular her botun günlük token'larını bildirir; SuperGrok ile birleştirilmiş bir hesap hiç bildirmez, bu nedenle yalnızca oturumları görünür. Grok Bot'un haftalık kotası, Cursor Bot'un hesabına giriş yapmışken aynı sunuculardan, aksi halde yalnızca kullanım sırasında yenilediği Bot'un kendi önbelleğinden gelir. SuperGrok ile birleştirilmiş bir hesabın Cursor ve Grok Bot için tek bir haftalık limiti vardır ve Cursor'ın bloğu bunu Cursor'ın yaptığı gibi gösterir. |

Kota okuma ve görev izni bildirimleri varsayılan olarak kapalıdır. Agent HUD’da **Ayarlar → Akıllı aracılar → Gemini Desktop** bölümünden açın ve istendiğinde Erişilebilirlik izni verin. Kotayı okumak için İngilizce Gemini arayüzünde **Settings → Usage limits** bölümünü açın ve Agent HUD’da yenileyin. Erişilebilirlik açıkken HUD, Gemini penceresinde görünen Task klasör izni isteklerini de bildirir. İsteği Gemini’de onaylayın veya iptal edin.

Ayrıca: **GLM Coding Plan**, **OpenCode Go**, **MiniMax** ve **Volcengine Ark** plan kotaları. Qoder, Qoder CN ve QoderWork'ü içerir; TRAE, TRAE CN'yi içerir ve Devin, CLI ile Devin Desktop'ı içerir.

</details>

## Topluluk

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [Katkıda bulunma](CONTRIBUTING.md)

Hata bildiriminde işletim sistemi, uygulama ve istemci sürümleriyle sorunu tekrarlama adımlarını belirtin. Görsellerden ve kayıtlardan anahtarları, eşleme kodlarını ve özel konuşmaları çıkarın.

### WeChat grubu · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="WeChat grubu · QR" width="232"></p>

Kod 7 Ocak 2027’ye kadar geçerlidir (Pekin saati). Süresi dolarsa veya grup doluysa Discord’u kullanın.

[Yol haritası](https://agenthud.app/docs/en/help/coming-soon/) · [Sık sorulan sorular](https://agenthud.app/docs/en/help/compare/) · [Geliştirici belgeleri](https://agenthud.app/docs/en/developers/architecture/) · [Sürüm etiketleri](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Yıldız geçmişi

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
