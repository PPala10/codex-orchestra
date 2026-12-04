# Orkestra

Terminalden bir iş planı oluştur, her alt göreve bir sağlayıcı ve model ata, sonuçları tek yerde topla. Her görev ayrı bir Codex CLI veya Antigravity oturumunda çalışır.

## Başlangıç

GitHub’dan depoyu klonla ve aşağıdaki komutları klonun kök dizininde çalıştır. Python 3.10 veya üzeri gerekir. Codex görevleri, ChatGPT hesabınla giriş yaptığın `codex` CLI’ı kullanır. Gemini görevleri için `agy` CLI’ında Antigravity hesabınla giriş yap. Model adlarını ilgili sağlayıcının kataloğundan seç.

```sh
./orkestra plan plan.json 'Projeyi incele ve öncelikli iyileştirmeleri öner'
./orkestra models codex
./orkestra models antigravity
./orkestra configure plan.json
./orkestra run plan.json --dry-run
./orkestra run plan.json -j 2
```

`plan`, hedefinden görevler çıkarırken çalışma dizinini salt okunur olarak inceler. Varsayılan olarak geçerli dizini kullanır. Başka bir projeyi incelemek için `--workspace DİZİN` ekle. Planı varsayılan olarak `gpt-6.2-astra` hazırlar. Kayıtlı Reasoning rolü bir Codex modeliyse (`--role-models` ile) plan o model ve eforla hazırlanır. `--model MODEL` her ikisini de geçersiz kılar. Hazır bir örnek plan için `./orkestra new ornek.json` komutu geçerli dizini temel alır. Her iki komut da yeni bir dosyaya yazar.

`configure` her görev için sağlayıcıyı ve model kimliğini düzenler. Enter mevcut seçimi korur. `--dry-run` görev eşlemesini, erişim modunu, bağımlılıkları ve Antigravity’ye verilecek dosyaları gösterir. `run` görev yanıtlarını ve JSON özeti planın yanındaki `.orkestra/runs/` dizinine kaydeder.

## Yerel `/orchestra` komutu

Terminalde `/orchestra` komutunu kullanmak için Codex CLI 0.173.0 tabanlı ayrı sürümü derle. macOS’te derleme için Git, `rustup` (proje Rust 1.99.1 kullanır), Command Line Tools ve internet bağlantısı gerekir. İlk derleme Codex kaynak kodunu GitHub’dan indirir, Cargo kilit dosyasındaki çalışma alanı sürümlerini eşitler ve derlenen dosyayı `.orkestra/native/` altında kurar.

```sh
./codex-orchestra --build
./codex-orchestra
```

Codex’te `/orchestra` yazıp Enter’a basınca doğrudan rol modelleri ekranı açılır. Ekranda Reasoning, Execution, Debugging ve Testing rolleri, Kaydet ile Plan oluştur, Planı önizle ve Planı çalıştır seçenekleri bulunur. Yukarı ve aşağı oklarla dolaş, Enter ile seç, Esc ile kapat. Panelin Rust kaynakları `native/` dizinindedir. `./codex-orchestra --build` bu dosyaları Codex kaynak ağacına kopyalar ve yamayı uygular. `./codex-orchestra` varsayılan olarak Orkestra projesini açar. Başka bir çalışma dizini için `-C DİZİN` kullanabilirsin.

### Kalıcı rol modelleri

`/orchestra` ekranında **Reasoning**, **Execution**, **Debugging** ve **Testing** rollerinden değiştirmek istediğini seç. Ardından sağlayıcıyı, modeli ve düşünme düzeyini seç. Kataloglar kurulu Codex ve Antigravity CLI’larından okunur. Antigravity hesabında sunulan Gemini ve Claude modelleri katalogda görünür. Dosyalara yazan Execution görevleri Codex CLI ile çalışır.

**Kaydet** seçeneği rol atamalarını kullanıcı ayarlarına yazar. Kaydetmeden Plan oluştur, Planı önizle veya Planı çalıştır seçersen değişiklikler önce kaydedilir. Daha sonra aynı özel Codex sürümünün sohbet alanından verdiğin işlerde Orkestra, ilgili alt görevleri kayıtlı sağlayıcı, model ve eforla planlar ve yürütür. Ayarlar yeni oturumlara taşınır. Kapatmak için rol atamalarını kaldırıp tekrar kaydet.

Codex’in **5 saatlik** kullanım kotasında %25’in altında kaldığında Orkestra, rol ataması **yapılmamış** uygun inceleme görevlerini Antigravity’ye yönlendirir. Sen bir role model atadıysan o rolün görevleri hiçbir zaman başka modele kaydırılmaz. Seçim hesabın kataloğuna bağlıdır. Analiz ve teşhiste Claude Sonnet, hafif doğrulamada Gemini Flash önceliklidir. Proje dizinine erişmesi veya yerel bir komut çalıştırması gereken görevler Codex’te kalır. Kullanım verisi güncel olduğunda eşik uygulanır.

## Codex içinden

Proje içindeki Orkestra becerisi `.agents/skills/orchestra/SKILL.md` dosyasında bulunur. Klonun kök dizininde bir Codex oturumu aç.

```sh
codex -C "$PWD"
```

Codex’te `/skills` menüsünden `orchestra` becerisini seç veya mesaj alanına `$orchestra /proje/dizini için öncelikli iyileştirmeleri çıkar` yaz. Açık Codex oturumu alt görevleri önerir ve her birine istediğin modeli atamana izin verir. Görevler, çalıştırmanı istediğinde başlar.

Beceriyi diğer projelerde de kullanmak için klonun kök dizininde aşağıdaki bağlantıyı oluştur. Komut, hedefte mevcut bir dosya, dizin veya bağlantı varsa durur. Ardından yeni bir Codex oturumu aç.

```sh
mkdir -p "$HOME/.agents/skills"
target="$HOME/.agents/skills/orchestra"
if [[ ! -e "$target" && ! -L "$target" ]]; then
  ln -s "$(pwd -P)/.agents/skills/orchestra" "$target"
else
  printf '%s\n' "Orkestra becerisi için hedef zaten var. $target"
fi
```

## `/orchestra` komutunu her projede kullanma

Klonun kökünde `./codex-orchestra --build` komutuyla özel Codex sürümünü derle. Yukarıdaki beceri bağlantısını da oluştur. Ardından aynı dizinde, özel Codex’i bulunduğun proje dizininden açmak için kullanıcı düzeyinde bir komut ekle.

```zsh
mkdir -p "$HOME/.local/bin"
orchestra_command="$HOME/.local/bin/codex-orchestra"
if [[ ! -e "$orchestra_command" && ! -L "$orchestra_command" ]]; then
  ln -s "$(pwd -P)/.orkestra/native/codex" "$orchestra_command"
else
  printf '%s\n' "Bağlantı hedefi zaten var. $orchestra_command"
fi
```

`codex-orchestra` komutunu her dizinden kullanmak için `~/.local/bin` dizininin `PATH` içinde olduğundan emin ol. Dizin `PATH` içinde yoksa `~/.zshrc` dosyana `export PATH="$HOME/.local/bin:$PATH"` satırını ekle.

Özel sürümü düz `codex` komutuyla açmak istiyorsan `~/.zshrc` dosyana şu zsh işlevini ekle.

```zsh
codex() {
  "$HOME/.local/bin/codex-orchestra" "$@"
}
```

`source ~/.zshrc` ile ayarı yükle. BIST Bot gibi çalışmak istediğin proje dizinine geç, `codex` veya `codex-orchestra` komutunu çalıştır ve Codex’in mesaj alanına `/orchestra` yaz. İlk sürümde komut `$orchestra` becerisini mesaj alanına ekler. Panel içeren bir derlemede Enter’a basınca Orkestra paneli açılır. Zsh işlevi etkileşimli terminaldeki `codex` çağrısını yönlendirir. Orkestra’nın alt süreçleri `PATH` üzerindeki `codex` çalıştırılabilir dosyasını kullanır.

## Görev planı

`workspace`, plan dosyasına göre çalışma dizinidir. `tasks` dizisindeki her görev `id`, `provider`, `model` ve `prompt` alanlarını içerir. Sağlayıcı olarak `codex` veya `antigravity` yaz. Görevin talimatını `prompt` alanında değiştir.

- `depends_on`, tamamlanmasını bekleyeceği görev kimliklerinin listesidir. Önceki görevlerin yanıtları, sağlayıcı farklı olsa da sonraki görevin girdisine eklenir.
- `effort`, isteğe bağlı düşünme düzeyidir. Seçtiğin sağlayıcı ve modelin desteklediği değeri kullan. Antigravity için katalogdaki tam model adını veya kimliğini seçebilirsin. Düşünme düzeyi model adında yer alıyorsa ayrıca belirtmen gerekmez.
- `write: true` yalnızca Codex görevleri içindir. Bu görevler çalışma dizinine yazabilir ve tek başına yürütülür.
- `files` yalnızca Antigravity görevleri içindir. Çalışma dizinine göre belirtilen dosyalar geçici bir dizine kopyalanır. Bu listeye yalnızca görevin gerektirdiği ve Antigravity ile paylaşmak istediğin dosyaları ekle. `depends_on` ile aktarılan yanıtları da buna göre seç.

Bağımsız görevler varsayılan olarak en fazla ikişer çalışır. `-j N` ile eşzamanlı görev sayısını değiştir.
