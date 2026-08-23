//! 轻量 i18n：常量字典 + 按当前语言查找，零重型依赖。
//!
//! 语言覆盖与 dsh-plugin-better-locale 一致（zh / en / ja / de / fr / pt / ko / ar / hi / id /
//! tr / vi / th / ru / it / nl / sv / pl / zh-HK / zh-TW / zh-MO）。支持 `{name}` 占位符插值。
//! 语言选择：环境变量 `DSH_PET_LANG` > 系统 locale > 默认中文。

use std::sync::Mutex;

/// 支持的语言
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    Zh,
    En,
    Ja,
    De,
    Fr,
    Pt,
    Ko,
    Ar,
    Hi,
    Id,
    Tr,
    Vi,
    Th,
    Ru,
    It,
    Nl,
    Sv,
    Pl,
    ZhHk,
    ZhTw,
    ZhMo,
}

impl Lang {
    pub const ALL: [Lang; 21] = [
        Lang::Zh,
        Lang::En,
        Lang::Ja,
        Lang::De,
        Lang::Fr,
        Lang::Pt,
        Lang::Ko,
        Lang::Ar,
        Lang::Hi,
        Lang::Id,
        Lang::Tr,
        Lang::Vi,
        Lang::Th,
        Lang::Ru,
        Lang::It,
        Lang::Nl,
        Lang::Sv,
        Lang::Pl,
        Lang::ZhHk,
        Lang::ZhTw,
        Lang::ZhMo,
    ];

    /// BCP-47 语言代码
    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
            Lang::Ja => "ja",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::Pt => "pt",
            Lang::Ko => "ko",
            Lang::Ar => "ar",
            Lang::Hi => "hi",
            Lang::Id => "id",
            Lang::Tr => "tr",
            Lang::Vi => "vi",
            Lang::Th => "th",
            Lang::Ru => "ru",
            Lang::It => "it",
            Lang::Nl => "nl",
            Lang::Sv => "sv",
            Lang::Pl => "pl",
            Lang::ZhHk => "zh-HK",
            Lang::ZhTw => "zh-TW",
            Lang::ZhMo => "zh-MO",
        }
    }

    /// 从 locale 字符串解析（首子标签匹配，zh 系列按地区分繁）。
    pub fn parse(s: &str) -> Option<Lang> {
        let lower = s.to_ascii_lowercase();
        if lower.starts_with("zh") {
            if lower.contains("hk") {
                return Some(Lang::ZhHk);
            }
            if lower.contains("tw") {
                return Some(Lang::ZhTw);
            }
            if lower.contains("mo") {
                return Some(Lang::ZhMo);
            }
            return Some(Lang::Zh);
        }
        let base = lower.split(['-', '_']).next().unwrap_or("");
        match base {
            "en" => Some(Lang::En),
            "ja" => Some(Lang::Ja),
            "de" => Some(Lang::De),
            "fr" => Some(Lang::Fr),
            "pt" => Some(Lang::Pt),
            "ko" => Some(Lang::Ko),
            "ar" => Some(Lang::Ar),
            "hi" => Some(Lang::Hi),
            "id" => Some(Lang::Id),
            "tr" => Some(Lang::Tr),
            "vi" => Some(Lang::Vi),
            "th" => Some(Lang::Th),
            "ru" => Some(Lang::Ru),
            "it" => Some(Lang::It),
            "nl" => Some(Lang::Nl),
            "sv" => Some(Lang::Sv),
            "pl" => Some(Lang::Pl),
            _ => None,
        }
    }

    fn dict(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Lang::Zh => ZH,
            Lang::En => EN,
            Lang::Ja => JA,
            Lang::De => DE,
            Lang::Fr => FR,
            Lang::Pt => PT,
            Lang::Ko => KO,
            Lang::Ar => AR,
            Lang::Hi => HI,
            Lang::Id => ID,
            Lang::Tr => TR,
            Lang::Vi => VI,
            Lang::Th => TH,
            Lang::Ru => RU,
            Lang::It => IT,
            Lang::Nl => NL,
            Lang::Sv => SV,
            Lang::Pl => PL,
            Lang::ZhHk => ZH_HK,
            Lang::ZhTw => ZH_TW,
            Lang::ZhMo => ZH_MO,
        }
    }
}

static CURRENT: Mutex<Lang> = Mutex::new(Lang::Zh);

/// 进程内当前语言（未调用 set_lang 时默认中文）
pub fn current_lang() -> Lang {
    *CURRENT.lock().unwrap()
}

/// 设置进程内当前语言
pub fn set_lang(lang: Lang) {
    *CURRENT.lock().unwrap() = lang;
}

/// 探测语言：`DSH_PET_LANG` 环境变量 > 系统 locale > 中文
pub fn detect_lang() -> Lang {
    if let Ok(v) = std::env::var("DSH_PET_LANG") {
        if let Some(lang) = Lang::parse(&v) {
            return lang;
        }
    }
    if let Some(locale) = sys_locale::get_locale() {
        if let Some(lang) = Lang::parse(&locale) {
            return lang;
        }
    }
    Lang::Zh
}

/// 取当前语言的文案（无占位符）
pub fn t(key: &'static str) -> &'static str {
    lookup(current_lang(), key)
}

/// 取当前语言的文案并插值 `{name}` 占位符
pub fn tr(key: &'static str, args: &[(&str, &str)]) -> String {
    let mut out = t(key).to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

fn lookup(lang: Lang, key: &'static str) -> &'static str {
    if let Some(v) = lang.dict().iter().find(|(k, _)| *k == key) {
        return v.1;
    }
    if let Some(v) = ZH.iter().find(|(k, _)| *k == key) {
        return v.1;
    }
    key
}

const ZH: &[(&str, &str)] = &[
    ("app.title", "DSH 桌宠"),
    ("tray.open_gui", "打开 DSH GUI"),
    ("tray.hide_bubble", "隐藏气泡"),
    ("tray.show_bubble", "显示气泡"),
    ("tray.sound", "状态提示音"),
    ("tray.test_sound", "测试提示音"),
    ("tray.scale_label", "鲸鱼大小 {size}%"),
    ("tray.scale_up", "放大"),
    ("tray.scale_down", "缩小"),
    ("tray.scale_reset", "重置（默认 {percent}%）"),
    ("tray.quit", "退出桌宠"),
    ("settings.title", "设置"),
    ("settings.sound", "声音提醒"),
    ("settings.endpoint", "DSH 地址"),
    ("settings.placeholder", "点击输入…"),
    ("bubble.starting.title", "启动中…"),
    ("bubble.starting.body", "正在连接 DSH"),
    ("bubble.offline.title", "连不上 DSH 😢"),
    ("bubble.offline.error", "GUI 无响应（{error}）"),
    ("bubble.offline.retry", "GUI 未启动，我会自动重试"),
    ("bubble.attention.title", "需要你确认 · {count} 项"),
    ("bubble.attention.approval", "「{session}」请求使用 {tool}"),
    ("bubble.attention.question", "「{session}」：{question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "正在干活…（{count} 个会话）"),
    ("bubble.session.item", "{n}. 「{title}」"),
    ("bubble.working.more_done", "另有 {count} 个已完成待查看"),
    ("bubble.done.title", "任务完成啦 🎉"),
    ("bubble.idle.title", "休息中 💤"),
    ("bubble.idle.body", "没有运行中的任务"),
    ("session.unnamed", "未命名会话"),
    ("session.placeholder", "某会话"),
];

const EN: &[(&str, &str)] = &[
    ("app.title", "DSH Pet"),
    ("tray.open_gui", "Open DSH GUI"),
    ("tray.hide_bubble", "Hide Bubble"),
    ("tray.show_bubble", "Show Bubble"),
    ("tray.sound", "Sound Alerts"),
    ("tray.test_sound", "Test Sound"),
    ("tray.scale_label", "Whale Size {size}%"),
    ("tray.scale_up", "Zoom In"),
    ("tray.scale_down", "Zoom Out"),
    ("tray.scale_reset", "Reset (Default {percent}%)"),
    ("tray.quit", "Quit Pet"),
    ("settings.title", "Settings"),
    ("settings.sound", "Sound Alerts"),
    ("settings.endpoint", "DSH Address"),
    ("settings.placeholder", "Click to type…"),
    ("bubble.starting.title", "Starting…"),
    ("bubble.starting.body", "Connecting to DSH"),
    ("bubble.offline.title", "Can't reach DSH 😢"),
    ("bubble.offline.error", "GUI not responding ({error})"),
    (
        "bubble.offline.retry",
        "GUI isn't running; I'll keep retrying",
    ),
    ("bubble.attention.title", "Needs your attention · {count}"),
    (
        "bubble.attention.approval",
        "\"{session}\" requests to use {tool}",
    ),
    ("bubble.attention.question", "\"{session}\": {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Working… ({count} sessions)"),
    ("bubble.session.item", "{n}. \"{title}\""),
    (
        "bubble.working.more_done",
        "{count} more finished to review",
    ),
    ("bubble.done.title", "All done 🎉"),
    ("bubble.idle.title", "Resting 💤"),
    ("bubble.idle.body", "No running tasks"),
    ("session.unnamed", "Untitled session"),
    ("session.placeholder", "a session"),
];

const JA: &[(&str, &str)] = &[
    ("app.title", "DSH ペット"),
    ("tray.open_gui", "DSH GUI を開く"),
    ("tray.hide_bubble", "バブルを隠す"),
    ("tray.show_bubble", "バブルを表示"),
    ("tray.sound", "通知音"),
    ("tray.test_sound", "通知音をテスト"),
    ("tray.scale_label", "クジラのサイズ {size}%"),
    ("tray.scale_up", "拡大"),
    ("tray.scale_down", "縮小"),
    ("tray.scale_reset", "リセット（既定 {percent}%）"),
    ("tray.quit", "ペットを終了"),
    ("settings.title", "設定"),
    ("settings.sound", "通知音"),
    ("settings.endpoint", "DSH アドレス"),
    ("settings.placeholder", "クリックして入力…"),
    ("bubble.starting.title", "起動中…"),
    ("bubble.starting.body", "DSH に接続しています"),
    ("bubble.offline.title", "DSH に接続できません 😢"),
    ("bubble.offline.error", "GUI が応答しません（{error}）"),
    (
        "bubble.offline.retry",
        "GUI が起動していません。自動的に再試行します",
    ),
    ("bubble.attention.title", "確認が必要です · {count} 件"),
    (
        "bubble.attention.approval",
        "「{session}」が {tool} の使用を要求しています",
    ),
    ("bubble.attention.question", "「{session}」：{question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "作業中…（{count} 件のセッション）"),
    ("bubble.session.item", "{n}. 「{title}」"),
    (
        "bubble.working.more_done",
        "ほかに {count} 件が完了しました",
    ),
    ("bubble.done.title", "完了しました 🎉"),
    ("bubble.idle.title", "休憩中 💤"),
    ("bubble.idle.body", "実行中のタスクはありません"),
    ("session.unnamed", "無題のセッション"),
    ("session.placeholder", "あるセッション"),
];

const DE: &[(&str, &str)] = &[
    ("app.title", "DSH-Haustier"),
    ("tray.open_gui", "DSH-GUI öffnen"),
    ("tray.hide_bubble", "Blase ausblenden"),
    ("tray.show_bubble", "Blase anzeigen"),
    ("tray.sound", "Benachrichtigungstöne"),
    ("tray.test_sound", "Ton testen"),
    ("tray.scale_label", "Wal-Größe {size}%"),
    ("tray.scale_up", "Vergrößern"),
    ("tray.scale_down", "Verkleinern"),
    ("tray.scale_reset", "Zurücksetzen (Standard {percent}%)"),
    ("tray.quit", "Haustier beenden"),
    ("settings.title", "Einstellungen"),
    ("settings.sound", "Benachrichtigungstöne"),
    ("settings.endpoint", "DSH-Adresse"),
    ("settings.placeholder", "Zum Eingeben klicken…"),
    ("bubble.starting.title", "Starte…"),
    ("bubble.starting.body", "Verbinde mit DSH"),
    ("bubble.offline.title", "DSH nicht erreichbar 😢"),
    ("bubble.offline.error", "GUI reagiert nicht ({error})"),
    (
        "bubble.offline.retry",
        "GUI läuft nicht; ich versuche es weiter",
    ),
    (
        "bubble.attention.title",
        "Deine Bestätigung nötig · {count}",
    ),
    (
        "bubble.attention.approval",
        "„{session}“ möchte {tool} verwenden",
    ),
    ("bubble.attention.question", "„{session}“: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Arbeite… ({count} Sitzungen)"),
    ("bubble.session.item", "{n}. „{title}“"),
    (
        "bubble.working.more_done",
        "{count} weitere abgeschlossen, noch nicht angesehen",
    ),
    ("bubble.done.title", "Fertig 🎉"),
    ("bubble.idle.title", "Ruhe 💤"),
    ("bubble.idle.body", "Keine laufenden Aufgaben"),
    ("session.unnamed", "Unbenannte Sitzung"),
    ("session.placeholder", "eine Sitzung"),
];

const FR: &[(&str, &str)] = &[
    ("app.title", "Animal de bureau DSH"),
    ("tray.open_gui", "Ouvrir l'interface DSH"),
    ("tray.hide_bubble", "Masquer la bulle"),
    ("tray.show_bubble", "Afficher la bulle"),
    ("tray.sound", "Alertes sonores"),
    ("tray.test_sound", "Tester le son"),
    ("tray.scale_label", "Taille de la baleine {size}%"),
    ("tray.scale_up", "Agrandir"),
    ("tray.scale_down", "Réduire"),
    ("tray.scale_reset", "Réinitialiser (défaut {percent}%)"),
    ("tray.quit", "Quitter l'animal"),
    ("settings.title", "Paramètres"),
    ("settings.sound", "Alertes sonores"),
    ("settings.endpoint", "Adresse DSH"),
    ("settings.placeholder", "Cliquer pour saisir…"),
    ("bubble.starting.title", "Démarrage…"),
    ("bubble.starting.body", "Connexion à DSH"),
    ("bubble.offline.title", "Impossible de joindre DSH 😢"),
    ("bubble.offline.error", "Interface sans réponse ({error})"),
    ("bubble.offline.retry", "Interface non lancée, je réessaie"),
    ("bubble.attention.title", "Confirmation requise · {count}"),
    (
        "bubble.attention.approval",
        "« {session} » demande à utiliser {tool}",
    ),
    ("bubble.attention.question", "« {session} » : {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "En cours… ({count} sessions)"),
    ("bubble.session.item", "{n}. « {title} »"),
    (
        "bubble.working.more_done",
        "{count} nouveaux terminés à consulter",
    ),
    ("bubble.done.title", "Terminé 🎉"),
    ("bubble.idle.title", "Repos 💤"),
    ("bubble.idle.body", "Aucune tâche en cours"),
    ("session.unnamed", "Session sans titre"),
    ("session.placeholder", "une session"),
];

const PT: &[(&str, &str)] = &[
    ("app.title", "Pet DSH"),
    ("tray.open_gui", "Abrir GUI do DSH"),
    ("tray.hide_bubble", "Ocultar balão"),
    ("tray.show_bubble", "Mostrar balão"),
    ("tray.sound", "Alertas sonoros"),
    ("tray.test_sound", "Testar som"),
    ("tray.scale_label", "Tamanho da baleia {size}%"),
    ("tray.scale_up", "Aumentar"),
    ("tray.scale_down", "Diminuir"),
    ("tray.scale_reset", "Redefinir (padrão {percent}%)"),
    ("tray.quit", "Sair do pet"),
    ("settings.title", "Configurações"),
    ("settings.sound", "Alertas sonoros"),
    ("settings.endpoint", "Endereço DSH"),
    ("settings.placeholder", "Clique para digitar…"),
    ("bubble.starting.title", "Iniciando…"),
    ("bubble.starting.body", "Conectando ao DSH"),
    (
        "bubble.offline.title",
        "Não foi possível conectar ao DSH 😢",
    ),
    ("bubble.offline.error", "GUI sem resposta ({error})"),
    (
        "bubble.offline.retry",
        "GUI não iniciado; vou tentar novamente",
    ),
    (
        "bubble.attention.title",
        "Precisa da sua confirmação · {count}",
    ),
    (
        "bubble.attention.approval",
        "« {session} » solicita o uso de {tool}",
    ),
    ("bubble.attention.question", "« {session} »: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Trabalhando… ({count} sessões)"),
    ("bubble.session.item", "{n}. « {title} »"),
    (
        "bubble.working.more_done",
        "mais {count} concluídos para revisar",
    ),
    ("bubble.done.title", "Concluído 🎉"),
    ("bubble.idle.title", "Descansando 💤"),
    ("bubble.idle.body", "Nenhuma tarefa em execução"),
    ("session.unnamed", "Sessão sem nome"),
    ("session.placeholder", "uma sessão"),
];

const KO: &[(&str, &str)] = &[
    ("app.title", "DSH 펫"),
    ("tray.open_gui", "DSH GUI 열기"),
    ("tray.hide_bubble", "말풍선 숨기기"),
    ("tray.show_bubble", "말풍선 표시"),
    ("tray.sound", "알림음"),
    ("tray.test_sound", "알림음 테스트"),
    ("tray.scale_label", "고래 크기 {size}%"),
    ("tray.scale_up", "크게"),
    ("tray.scale_down", "작게"),
    ("tray.scale_reset", "초기화 (기본 {percent}%)"),
    ("tray.quit", "펫 종료"),
    ("settings.title", "설정"),
    ("settings.sound", "알림음"),
    ("settings.endpoint", "DSH 주소"),
    ("settings.placeholder", "클릭하여 입력…"),
    ("bubble.starting.title", "시작 중…"),
    ("bubble.starting.body", "DSH에 연결 중"),
    ("bubble.offline.title", "DSH에 연결할 수 없음 😢"),
    ("bubble.offline.error", "GUI 응답 없음 ({error})"),
    (
        "bubble.offline.retry",
        "GUI가 실행되지 않음. 다시 시도합니다",
    ),
    ("bubble.attention.title", "확인 필요 · {count}건"),
    (
        "bubble.attention.approval",
        "「{session}」이(가) {tool} 사용을 요청합니다",
    ),
    ("bubble.attention.question", "「{session}」: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "작업 중… ({count}개 세션)"),
    ("bubble.session.item", "{n}. 「{title}」"),
    (
        "bubble.working.more_done",
        "완료되어 확인할 항목 {count}개 더",
    ),
    ("bubble.done.title", "완료 🎉"),
    ("bubble.idle.title", "휴식 중 💤"),
    ("bubble.idle.body", "실행 중인 작업 없음"),
    ("session.unnamed", "이름 없는 세션"),
    ("session.placeholder", "세션"),
];

const AR: &[(&str, &str)] = &[
    ("app.title", "حيوان DSH الأليف"),
    ("tray.open_gui", "فتح واجهة DSH"),
    ("tray.hide_bubble", "إخفاء الفقاعة"),
    ("tray.show_bubble", "إظهار الفقاعة"),
    ("tray.sound", "تنبيهات الصوت"),
    ("tray.test_sound", "اختبار الصوت"),
    ("tray.scale_label", "حجم الحوت {size}%"),
    ("tray.scale_up", "تكبير"),
    ("tray.scale_down", "تصغير"),
    ("tray.scale_reset", "إعادة تعيين (الافتراضي {percent}%)"),
    ("tray.quit", "إنهاء الحيوان"),
    ("settings.title", "الإعدادات"),
    ("settings.sound", "تنبيهات الصوت"),
    ("settings.endpoint", "عنوان DSH"),
    ("settings.placeholder", "انقر للإدخال…"),
    ("bubble.starting.title", "جارٍ البدء…"),
    ("bubble.starting.body", "جارٍ الاتصال بـ DSH"),
    ("bubble.offline.title", "تعذّر الاتصال بـ DSH 😢"),
    ("bubble.offline.error", "الواجهة لا تستجيب ({error})"),
    ("bubble.offline.retry", "الواجهة غير مشغّلة، سأعيد المحاولة"),
    ("bubble.attention.title", "يلزم تأكيدك · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» يطلب استخدام {tool}",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "جارٍ العمل… ({count} جلسات)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "{count} مهام أخرى مكتملة بانتظار المراجعة",
    ),
    ("bubble.done.title", "اكتمل 🎉"),
    ("bubble.idle.title", "يستريح 💤"),
    ("bubble.idle.body", "لا توجد مهام قيد التشغيل"),
    ("session.unnamed", "جلسة بدون اسم"),
    ("session.placeholder", "جلسة ما"),
];

const HI: &[(&str, &str)] = &[
    ("app.title", "DSH पेट"),
    ("tray.open_gui", "DSH GUI खोलें"),
    ("tray.hide_bubble", "बबल छिपाएँ"),
    ("tray.show_bubble", "बबल दिखाएँ"),
    ("tray.sound", "ध्वनि सूचनाएँ"),
    ("tray.test_sound", "ध्वनि जाँचें"),
    ("tray.scale_label", "व्हेल का आकार {size}%"),
    ("tray.scale_up", "बड़ा करें"),
    ("tray.scale_down", "छोटा करें"),
    ("tray.scale_reset", "रीसेट करें (डिफ़ॉल्ट {percent}%)"),
    ("tray.quit", "पेट बंद करें"),
    ("settings.title", "सेटिंग्स"),
    ("settings.sound", "ध्वनि सूचनाएँ"),
    ("settings.endpoint", "DSH पता"),
    ("settings.placeholder", "टाइप करने के लिए क्लिक करें…"),
    ("bubble.starting.title", "शुरू हो रहा है…"),
    ("bubble.starting.body", "DSH से कनेक्ट हो रहा है"),
    ("bubble.offline.title", "DSH से कनेक्ट नहीं हो पा रहा 😢"),
    ("bubble.offline.error", "GUI प्रतिक्रिया नहीं दे रहा ({error})"),
    ("bubble.offline.retry", "GUI शुरू नहीं है; पुनः प्रयास करूँगा"),
    ("bubble.attention.title", "आपकी पुष्टि चाहिए · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» {tool} उपयोग करने का अनुरोध करता है",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "काम जारी… ({count} सत्र)"),
    ("bubble.session.item", "{n}. «{title}»"),
    ("bubble.working.more_done", "{count} और पूर्ण हुए, देखने बाकी हैं"),
    ("bubble.done.title", "पूर्ण 🎉"),
    ("bubble.idle.title", "आराम 💤"),
    ("bubble.idle.body", "कोई चालू कार्य नहीं"),
    ("session.unnamed", "अनाम सत्र"),
    ("session.placeholder", "एक सत्र"),
];

const ID: &[(&str, &str)] = &[
    ("app.title", "Peliharaan DSH"),
    ("tray.open_gui", "Buka GUI DSH"),
    ("tray.hide_bubble", "Sembunyikan Gelembung"),
    ("tray.show_bubble", "Tampilkan Gelembung"),
    ("tray.sound", "Peringatan Suara"),
    ("tray.test_sound", "Uji Suara"),
    ("tray.scale_label", "Ukuran Paus {size}%"),
    ("tray.scale_up", "Perbesar"),
    ("tray.scale_down", "Perkecil"),
    ("tray.scale_reset", "Reset (default {percent}%)"),
    ("tray.quit", "Keluar dari Peliharaan"),
    ("settings.title", "Pengaturan"),
    ("settings.sound", "Peringatan Suara"),
    ("settings.endpoint", "Alamat DSH"),
    ("settings.placeholder", "Klik untuk mengetik…"),
    ("bubble.starting.title", "Memulai…"),
    ("bubble.starting.body", "Menghubungkan ke DSH"),
    ("bubble.offline.title", "Tidak dapat terhubung ke DSH 😢"),
    ("bubble.offline.error", "GUI tidak merespons ({error})"),
    (
        "bubble.offline.retry",
        "GUI belum berjalan; saya akan coba lagi",
    ),
    ("bubble.attention.title", "Perlu konfirmasi Anda · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» meminta izin memakai {tool}",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Sedang bekerja… ({count} sesi)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "{count} lagi selesai untuk dilihat",
    ),
    ("bubble.done.title", "Selesai 🎉"),
    ("bubble.idle.title", "Istirahat 💤"),
    ("bubble.idle.body", "Tidak ada tugas berjalan"),
    ("session.unnamed", "Sesi tanpa nama"),
    ("session.placeholder", "sebuah sesi"),
];

const TR: &[(&str, &str)] = &[
    ("app.title", "DSH Evcil Hayvan"),
    ("tray.open_gui", "DSH arayüzünü aç"),
    ("tray.hide_bubble", "Balonu gizle"),
    ("tray.show_bubble", "Balonu göster"),
    ("tray.sound", "Ses alarmları"),
    ("tray.test_sound", "Sesi test et"),
    ("tray.scale_label", "Balina boyutu {size}%"),
    ("tray.scale_up", "Büyüt"),
    ("tray.scale_down", "Küçült"),
    ("tray.scale_reset", "Sıfırla (varsayılan {percent}%)"),
    ("tray.quit", "Evcil hayvandan çık"),
    ("settings.title", "Ayarlar"),
    ("settings.sound", "Ses alarmları"),
    ("settings.endpoint", "DSH adresi"),
    ("settings.placeholder", "Yazmak için tıklayın…"),
    ("bubble.starting.title", "Başlatılıyor…"),
    ("bubble.starting.body", "DSH'ye bağlanılıyor"),
    ("bubble.offline.title", "DSH'ye bağlanılamıyor 😢"),
    ("bubble.offline.error", "Arayüz yanıt vermiyor ({error})"),
    (
        "bubble.offline.retry",
        "Arayüz çalışmıyor; tekrar deneyeceğim",
    ),
    ("bubble.attention.title", "Onayınız gerekiyor · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» {tool} kullanmak istiyor",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Çalışıyor… ({count} oturum)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "{count} tamamlanmış daha, incelenecek",
    ),
    ("bubble.done.title", "Tamamlandı 🎉"),
    ("bubble.idle.title", "Dinleniyor 💤"),
    ("bubble.idle.body", "Çalışan görev yok"),
    ("session.unnamed", "Adsız oturum"),
    ("session.placeholder", "bir oturum"),
];

const VI: &[(&str, &str)] = &[
    ("app.title", "Thú cưng DSH"),
    ("tray.open_gui", "Mở giao diện DSH"),
    ("tray.hide_bubble", "Ẩn bong bóng"),
    ("tray.show_bubble", "Hiện bong bóng"),
    ("tray.sound", "Âm báo"),
    ("tray.test_sound", "Kiểm tra âm báo"),
    ("tray.scale_label", "Kích thước cá voi {size}%"),
    ("tray.scale_up", "Phóng to"),
    ("tray.scale_down", "Thu nhỏ"),
    ("tray.scale_reset", "Đặt lại (mặc định {percent}%)"),
    ("tray.quit", "Thoát thú cưng"),
    ("settings.title", "Cài đặt"),
    ("settings.sound", "Âm báo"),
    ("settings.endpoint", "Địa chỉ DSH"),
    ("settings.placeholder", "Bấm để nhập…"),
    ("bubble.starting.title", "Đang khởi động…"),
    ("bubble.starting.body", "Đang kết nối tới DSH"),
    ("bubble.offline.title", "Không kết nối được DSH 😢"),
    ("bubble.offline.error", "Giao diện không phản hồi ({error})"),
    (
        "bubble.offline.retry",
        "Giao diện chưa chạy; tôi sẽ thử lại",
    ),
    ("bubble.attention.title", "Cần bạn xác nhận · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» yêu cầu dùng {tool}",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Đang làm việc… ({count} phiên)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "thêm {count} mục hoàn thành để xem",
    ),
    ("bubble.done.title", "Hoàn tất 🎉"),
    ("bubble.idle.title", "Nghỉ ngơi 💤"),
    ("bubble.idle.body", "Không có tác vụ đang chạy"),
    ("session.unnamed", "Phiên chưa đặt tên"),
    ("session.placeholder", "một phiên"),
];

const TH: &[(&str, &str)] = &[
    ("app.title", "สัตว์เลี้ยง DSH"),
    ("tray.open_gui", "เปิด GUI ของ DSH"),
    ("tray.hide_bubble", "ซ่อนฟองคำพูด"),
    ("tray.show_bubble", "แสดงฟองคำพูด"),
    ("tray.sound", "การแจ้งเตือนด้วยเสียง"),
    ("tray.test_sound", "ทดสอบเสียง"),
    ("tray.scale_label", "ขนาดวาฬ {size}%"),
    ("tray.scale_up", "ขยาย"),
    ("tray.scale_down", "ย่อ"),
    ("tray.scale_reset", "รีเซ็ต (ค่าเริ่มต้น {percent}%)"),
    ("tray.quit", "ออกจากสัตว์เลี้ยง"),
    ("settings.title", "การตั้งค่า"),
    ("settings.sound", "การแจ้งเตือนด้วยเสียง"),
    ("settings.endpoint", "ที่อยู่ DSH"),
    ("settings.placeholder", "คลิกเพื่อพิมพ์…"),
    ("bubble.starting.title", "กำลังเริ่ม…"),
    ("bubble.starting.body", "กำลังเชื่อมต่อกับ DSH"),
    ("bubble.offline.title", "ไม่สามารถเชื่อมต่อ DSH ได้ 😢"),
    ("bubble.offline.error", "GUI ไม่ตอบสนอง ({error})"),
    ("bubble.offline.retry", "GUI ยังไม่เปิด; จะลองใหม่"),
    ("bubble.attention.title", "ต้องให้คุณยืนยัน · {count}"),
    ("bubble.attention.approval", "«{session}» ขอใช้ {tool}"),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "กำลังทำงาน… ({count} เซสชัน)"),
    ("bubble.session.item", "{n}. «{title}»"),
    ("bubble.working.more_done", "อีก {count} รายการที่เสร็จให้ดู"),
    ("bubble.done.title", "เสร็จสิ้น 🎉"),
    ("bubble.idle.title", "กำลังพัก 💤"),
    ("bubble.idle.body", "ไม่มีงานที่กำลังทำงาน"),
    ("session.unnamed", "เซสชันไม่มีชื่อ"),
    ("session.placeholder", "เซสชันหนึ่ง"),
];

const RU: &[(&str, &str)] = &[
    ("app.title", "Питомец DSH"),
    ("tray.open_gui", "Открыть GUI DSH"),
    ("tray.hide_bubble", "Скрыть пузырь"),
    ("tray.show_bubble", "Показать пузырь"),
    ("tray.sound", "Звуковые уведомления"),
    ("tray.test_sound", "Проверить звук"),
    ("tray.scale_label", "Размер кита {size}%"),
    ("tray.scale_up", "Увеличить"),
    ("tray.scale_down", "Уменьшить"),
    ("tray.scale_reset", "Сбросить (по умолчанию {percent}%)"),
    ("tray.quit", "Выйти из питомца"),
    ("settings.title", "Настройки"),
    ("settings.sound", "Звуковые уведомления"),
    ("settings.endpoint", "Адрес DSH"),
    ("settings.placeholder", "Нажмите, чтобы ввести…"),
    ("bubble.starting.title", "Запуск…"),
    ("bubble.starting.body", "Подключение к DSH"),
    ("bubble.offline.title", "Не удаётся подключиться к DSH 😢"),
    ("bubble.offline.error", "GUI не отвечает ({error})"),
    ("bubble.offline.retry", "GUI не запущен; буду повторять"),
    (
        "bubble.attention.title",
        "Нужно ваше подтверждение · {count}",
    ),
    (
        "bubble.attention.approval",
        "«{session}» запрашивает использование {tool}",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Работаю… ({count} сеансов)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "ещё {count} завершённых для просмотра",
    ),
    ("bubble.done.title", "Готово 🎉"),
    ("bubble.idle.title", "Отдых 💤"),
    ("bubble.idle.body", "Нет выполняемых задач"),
    ("session.unnamed", "Сеанс без названия"),
    ("session.placeholder", "сеанс"),
];

const IT: &[(&str, &str)] = &[
    ("app.title", "Pet DSH"),
    ("tray.open_gui", "Apri GUI DSH"),
    ("tray.hide_bubble", "Nascondi fumetto"),
    ("tray.show_bubble", "Mostra fumetto"),
    ("tray.sound", "Avvisi sonori"),
    ("tray.test_sound", "Prova suono"),
    ("tray.scale_label", "Dimensioni balena {size}%"),
    ("tray.scale_up", "Ingrandisci"),
    ("tray.scale_down", "Riduci"),
    ("tray.scale_reset", "Reimposta (predefinito {percent}%)"),
    ("tray.quit", "Esci dal pet"),
    ("settings.title", "Impostazioni"),
    ("settings.sound", "Avvisi sonori"),
    ("settings.endpoint", "Indirizzo DSH"),
    ("settings.placeholder", "Clicca per digitare…"),
    ("bubble.starting.title", "Avvio…"),
    ("bubble.starting.body", "Connessione a DSH"),
    ("bubble.offline.title", "Impossibile contattare DSH 😢"),
    ("bubble.offline.error", "GUI non risponde ({error})"),
    ("bubble.offline.retry", "GUI non avviato; riproverò"),
    ("bubble.attention.title", "Serve la tua conferma · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» richiede di usare {tool}",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    (
        "bubble.working.title",
        "Lavoro in corso… ({count} sessioni)",
    ),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "altri {count} completati da vedere",
    ),
    ("bubble.done.title", "Fatto 🎉"),
    ("bubble.idle.title", "Riposo 💤"),
    ("bubble.idle.body", "Nessuna attività in esecuzione"),
    ("session.unnamed", "Sessione senza nome"),
    ("session.placeholder", "una sessione"),
];

const NL: &[(&str, &str)] = &[
    ("app.title", "DSH-huisdier"),
    ("tray.open_gui", "DSH-GUI openen"),
    ("tray.hide_bubble", "Bubbel verbergen"),
    ("tray.show_bubble", "Bubbel tonen"),
    ("tray.sound", "Geluidsmeldingen"),
    ("tray.test_sound", "Geluid testen"),
    ("tray.scale_label", "Walvisgrootte {size}%"),
    ("tray.scale_up", "Vergroten"),
    ("tray.scale_down", "Verkleinen"),
    ("tray.scale_reset", "Resetten (standaard {percent}%)"),
    ("tray.quit", "Huisdier afsluiten"),
    ("settings.title", "Instellingen"),
    ("settings.sound", "Geluidsmeldingen"),
    ("settings.endpoint", "DSH-adres"),
    ("settings.placeholder", "Klikken om te typen…"),
    ("bubble.starting.title", "Opstarten…"),
    ("bubble.starting.body", "Verbinden met DSH"),
    ("bubble.offline.title", "Geen verbinding met DSH 😢"),
    ("bubble.offline.error", "GUI reageert niet ({error})"),
    (
        "bubble.offline.retry",
        "GUI draait niet; ik blijf het proberen",
    ),
    ("bubble.attention.title", "Jouw bevestiging nodig · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» vraagt om {tool} te gebruiken",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Bezig… ({count} sessies)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "nog {count} voltooid om te bekijken",
    ),
    ("bubble.done.title", "Klaar 🎉"),
    ("bubble.idle.title", "Rust 💤"),
    ("bubble.idle.body", "Geen actieve taken"),
    ("session.unnamed", "Naamloze sessie"),
    ("session.placeholder", "een sessie"),
];

const SV: &[(&str, &str)] = &[
    ("app.title", "DSH-husdjur"),
    ("tray.open_gui", "Öppna DSH-GUI"),
    ("tray.hide_bubble", "Dölj pratbubbla"),
    ("tray.show_bubble", "Visa pratbubbla"),
    ("tray.sound", "Ljudaviseringar"),
    ("tray.test_sound", "Testa ljud"),
    ("tray.scale_label", "Valstorlek {size}%"),
    ("tray.scale_up", "Förstora"),
    ("tray.scale_down", "Förminska"),
    ("tray.scale_reset", "Återställ (standard {percent}%)"),
    ("tray.quit", "Avsluta husdjuret"),
    ("settings.title", "Inställningar"),
    ("settings.sound", "Ljudaviseringar"),
    ("settings.endpoint", "DSH-adress"),
    ("settings.placeholder", "Klicka för att skriva…"),
    ("bubble.starting.title", "Startar…"),
    ("bubble.starting.body", "Ansluter till DSH"),
    ("bubble.offline.title", "Kan inte nå DSH 😢"),
    ("bubble.offline.error", "GUI svarar inte ({error})"),
    ("bubble.offline.retry", "GUI körs inte; jag försöker igen"),
    ("bubble.attention.title", "Kräver din bekräftelse · {count}"),
    (
        "bubble.attention.approval",
        "«{session}» begär att få använda {tool}",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Arbetar… ({count} sessioner)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "ytterligare {count} klara att se",
    ),
    ("bubble.done.title", "Klart 🎉"),
    ("bubble.idle.title", "Vilar 💤"),
    ("bubble.idle.body", "Inga pågående uppgifter"),
    ("session.unnamed", "Namnlös session"),
    ("session.placeholder", "en session"),
];

const PL: &[(&str, &str)] = &[
    ("app.title", "Zwierzak DSH"),
    ("tray.open_gui", "Otwórz GUI DSH"),
    ("tray.hide_bubble", "Ukryj dymek"),
    ("tray.show_bubble", "Pokaż dymek"),
    ("tray.sound", "Dźwięki powiadomień"),
    ("tray.test_sound", "Przetestuj dźwięk"),
    ("tray.scale_label", "Rozmiar wieloryba {size}%"),
    ("tray.scale_up", "Powiększ"),
    ("tray.scale_down", "Pomniejsz"),
    ("tray.scale_reset", "Resetuj (domyślnie {percent}%)"),
    ("tray.quit", "Zamknij zwierzaka"),
    ("settings.title", "Ustawienia"),
    ("settings.sound", "Dźwięki powiadomień"),
    ("settings.endpoint", "Adres DSH"),
    ("settings.placeholder", "Kliknij, aby wpisać…"),
    ("bubble.starting.title", "Uruchamianie…"),
    ("bubble.starting.body", "Łączenie z DSH"),
    ("bubble.offline.title", "Nie można połączyć się z DSH 😢"),
    ("bubble.offline.error", "GUI nie odpowiada ({error})"),
    (
        "bubble.offline.retry",
        "GUI nie działa; będę ponawiać próby",
    ),
    (
        "bubble.attention.title",
        "Wymaga Twojego potwierdzenia · {count}",
    ),
    (
        "bubble.attention.approval",
        "«{session}» prosi o użycie {tool}",
    ),
    ("bubble.attention.question", "«{session}»: {question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "Pracuję… ({count} sesji)"),
    ("bubble.session.item", "{n}. «{title}»"),
    (
        "bubble.working.more_done",
        "ponad to {count} ukończonych do przejrzenia",
    ),
    ("bubble.done.title", "Gotowe 🎉"),
    ("bubble.idle.title", "Odpoczynek 💤"),
    ("bubble.idle.body", "Brak uruchomionych zadań"),
    ("session.unnamed", "Sesja bez nazwy"),
    ("session.placeholder", "jakaś sesja"),
];

const ZH_HK: &[(&str, &str)] = &[
    ("app.title", "DSH 桌面寵物"),
    ("tray.open_gui", "開啟 DSH GUI"),
    ("tray.hide_bubble", "隱藏氣泡"),
    ("tray.show_bubble", "顯示氣泡"),
    ("tray.sound", "狀態提示音"),
    ("tray.test_sound", "測試提示音"),
    ("tray.scale_label", "鯨魚大小 {size}%"),
    ("tray.scale_up", "放大"),
    ("tray.scale_down", "縮小"),
    ("tray.scale_reset", "重設（預設 {percent}%）"),
    ("tray.quit", "退出桌寵"),
    ("settings.title", "設定"),
    ("settings.sound", "聲音提醒"),
    ("settings.endpoint", "DSH 地址"),
    ("settings.placeholder", "點擊輸入…"),
    ("bubble.starting.title", "啟動中…"),
    ("bubble.starting.body", "正在連接 DSH"),
    ("bubble.offline.title", "連唔上 DSH 😢"),
    ("bubble.offline.error", "GUI 冇回應（{error}）"),
    ("bubble.offline.retry", "GUI 未啟動，我會自動重試"),
    ("bubble.attention.title", "需要你確認 · {count} 項"),
    ("bubble.attention.approval", "「{session}」要求使用 {tool}"),
    ("bubble.attention.question", "「{session}」：{question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "做緊嘢…（{count} 個會話）"),
    ("bubble.session.item", "{n}. 「{title}」"),
    ("bubble.working.more_done", "另有 {count} 個已完成待查看"),
    ("bubble.done.title", "搞掂啦 🎉"),
    ("bubble.idle.title", "休息緊 💤"),
    ("bubble.idle.body", "冇運行中嘅任務"),
    ("session.unnamed", "未命名會話"),
    ("session.placeholder", "某個會話"),
];

const ZH_TW: &[(&str, &str)] = &[
    ("app.title", "DSH 桌面寵物"),
    ("tray.open_gui", "開啟 DSH GUI"),
    ("tray.hide_bubble", "隱藏氣泡"),
    ("tray.show_bubble", "顯示氣泡"),
    ("tray.sound", "狀態提示音"),
    ("tray.test_sound", "測試提示音"),
    ("tray.scale_label", "鯨魚大小 {size}%"),
    ("tray.scale_up", "放大"),
    ("tray.scale_down", "縮小"),
    ("tray.scale_reset", "重設（預設 {percent}%）"),
    ("tray.quit", "結束桌寵"),
    ("settings.title", "設定"),
    ("settings.sound", "聲音提醒"),
    ("settings.endpoint", "DSH 位址"),
    ("settings.placeholder", "點擊輸入…"),
    ("bubble.starting.title", "啟動中…"),
    ("bubble.starting.body", "正在連接 DSH"),
    ("bubble.offline.title", "無法連上 DSH 😢"),
    ("bubble.offline.error", "GUI 無回應（{error}）"),
    ("bubble.offline.retry", "GUI 未啟動，我會自動重試"),
    ("bubble.attention.title", "需要您確認 · {count} 項"),
    ("bubble.attention.approval", "「{session}」要求使用 {tool}"),
    ("bubble.attention.question", "「{session}」：{question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "正在執行…（{count} 個會話）"),
    ("bubble.session.item", "{n}. 「{title}」"),
    ("bubble.working.more_done", "另有 {count} 個已完成待查看"),
    ("bubble.done.title", "任務完成啦 🎉"),
    ("bubble.idle.title", "休息中 💤"),
    ("bubble.idle.body", "沒有執行中的任務"),
    ("session.unnamed", "未命名會話"),
    ("session.placeholder", "某會話"),
];

const ZH_MO: &[(&str, &str)] = &[
    ("app.title", "DSH 桌面寵物"),
    ("tray.open_gui", "開啟 DSH 介面"),
    ("tray.hide_bubble", "隱藏氣泡"),
    ("tray.show_bubble", "顯示氣泡"),
    ("tray.sound", "狀態提示音"),
    ("tray.test_sound", "測試提示音"),
    ("tray.scale_label", "鯨魚大小 {size}%"),
    ("tray.scale_up", "放大"),
    ("tray.scale_down", "縮小"),
    ("tray.scale_reset", "重設（預設 {percent}%）"),
    ("tray.quit", "退出桌寵"),
    ("settings.title", "設定"),
    ("settings.sound", "聲音提醒"),
    ("settings.endpoint", "DSH 地址"),
    ("settings.placeholder", "點擊輸入…"),
    ("bubble.starting.title", "啟動中…"),
    ("bubble.starting.body", "正在連接 DSH"),
    ("bubble.offline.title", "連唔到 DSH 😢"),
    ("bubble.offline.error", "GUI 冇應答（{error}）"),
    ("bubble.offline.retry", "GUI 未啟動，我會自動重試"),
    ("bubble.attention.title", "需要你確認 · {count} 項"),
    ("bubble.attention.approval", "「{session}」請求使用 {tool}"),
    ("bubble.attention.question", "「{session}」：{question}"),
    ("bubble.list.item", "{n}. {text}"),
    ("bubble.working.title", "做緊嘢…（{count} 個會話）"),
    ("bubble.session.item", "{n}. 「{title}」"),
    ("bubble.working.more_done", "另有 {count} 個已完成待查閱"),
    ("bubble.done.title", "搞掂晒 🎉"),
    ("bubble.idle.title", "休息緊 💤"),
    ("bubble.idle.body", "冇正在執行嘅任務"),
    ("session.unnamed", "未命名會話"),
    ("session.placeholder", "某個會話"),
];

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_KEYS: [&str; 32] = [
        "app.title",
        "tray.open_gui",
        "tray.hide_bubble",
        "tray.show_bubble",
        "tray.sound",
        "tray.test_sound",
        "tray.scale_label",
        "tray.scale_up",
        "tray.scale_down",
        "tray.scale_reset",
        "tray.quit",
        "settings.title",
        "settings.sound",
        "settings.endpoint",
        "settings.placeholder",
        "bubble.starting.title",
        "bubble.starting.body",
        "bubble.offline.title",
        "bubble.offline.error",
        "bubble.offline.retry",
        "bubble.attention.title",
        "bubble.attention.approval",
        "bubble.attention.question",
        "bubble.list.item",
        "bubble.working.title",
        "bubble.session.item",
        "bubble.working.more_done",
        "bubble.done.title",
        "bubble.idle.title",
        "bubble.idle.body",
        "session.unnamed",
        "session.placeholder",
    ];

    #[test]
    fn all_langs_cover_all_keys() {
        let zh_keys: Vec<&str> = ZH.iter().map(|(k, _)| *k).collect();
        assert_eq!(zh_keys, ALL_KEYS.to_vec());
        for lang in Lang::ALL {
            let dict = lang.dict();
            for key in ALL_KEYS {
                assert!(
                    dict.iter().any(|(k, _)| *k == key),
                    "{} 缺少 key '{key}'",
                    lang.code()
                );
            }
        }
    }

    #[test]
    fn no_duplicate_keys_in_any_lang() {
        for lang in Lang::ALL {
            let keys: Vec<&str> = lang.dict().iter().map(|(k, _)| *k).collect();
            let mut sorted = keys.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), keys.len(), "{} 存在重复 key", lang.code());
        }
    }

    #[test]
    fn unknown_key_falls_back_to_key() {
        set_lang(Lang::Zh);
        assert_eq!(t("no.such.key"), "no.such.key");
    }

    #[test]
    fn interpolation_replaces_placeholders() {
        set_lang(Lang::Zh);
        assert_eq!(
            tr("tray.scale_reset", &[("percent", "67")]),
            "重置（默认 67%）"
        );
        set_lang(Lang::En);
        assert_eq!(
            tr("tray.scale_reset", &[("percent", "67")]),
            "Reset (Default 67%)"
        );
        set_lang(Lang::Zh);
    }

    #[test]
    fn parse_locale_strings() {
        assert_eq!(Lang::parse("zh-CN"), Some(Lang::Zh));
        assert_eq!(Lang::parse("zh-Hans"), Some(Lang::Zh));
        assert_eq!(Lang::parse("zh-HK"), Some(Lang::ZhHk));
        assert_eq!(Lang::parse("zh-hant-tw"), Some(Lang::ZhTw));
        assert_eq!(Lang::parse("zh-MO"), Some(Lang::ZhMo));
        assert_eq!(Lang::parse("en-US"), Some(Lang::En));
        assert_eq!(Lang::parse("ja_JP"), Some(Lang::Ja));
        assert_eq!(Lang::parse("pt-BR"), Some(Lang::Pt));
        assert_eq!(Lang::parse("xx"), None);
        assert_eq!(Lang::parse(""), None);
    }

    #[test]
    fn system_locale_resolves_to_supported_lang() {
        let lang = detect_lang();
        assert!(Lang::ALL.contains(&lang));
    }
}
