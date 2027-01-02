//! Every word the manager shows, in each language it speaks. An entry that lacks a language does
//! not compile. Names the game itself shows in English (MODS, CUSTOM PILOTS, AUTO, SEMI) stay so.

use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    /// Simplified Chinese.
    ZhHans,
    /// Traditional Chinese.
    ZhHant,
    Ja,
    /// Korean.
    Ko,
    /// Spanish.
    Es,
    Ru,
    /// Brazilian Portuguese.
    PtBr,
    /// Greek.
    El,
    /// German.
    De,
    Fr,
    /// Canadian French.
    FrCa,
    Pl,
    /// Ukrainian.
    Uk,
}

impl Lang {
    /// Every language, in declaration order.
    pub const ALL: [Self; 14] = [
        Self::En,
        Self::ZhHans,
        Self::ZhHant,
        Self::Ja,
        Self::Ko,
        Self::Es,
        Self::Ru,
        Self::PtBr,
        Self::El,
        Self::De,
        Self::Fr,
        Self::FrCa,
        Self::Pl,
        Self::Uk,
    ];

    /// The tag of the language, such as `pt-BR`.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::ZhHans => "zh-Hans",
            Self::ZhHant => "zh-Hant",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Es => "es",
            Self::Ru => "ru",
            Self::PtBr => "pt-BR",
            Self::El => "el",
            Self::De => "de",
            Self::Fr => "fr",
            Self::FrCa => "fr-CA",
            Self::Pl => "pl",
            Self::Uk => "uk",
        }
    }

    /// The language of a locale tag such as `zh-TW` or `ja-JP`.
    pub fn from_locale(tag: &str) -> Self {
        let tag = tag.to_ascii_lowercase().replace('_', "-");
        let has = |part: &str| tag.split('-').any(|p| p == part);
        match tag.split('-').next() {
            Some("ja") => Self::Ja,
            Some("ko") => Self::Ko,
            Some("es") => Self::Es,
            Some("ru") => Self::Ru,
            // The one Portuguese there is, so it serves every region.
            Some("pt") => Self::PtBr,
            Some("el") => Self::El,
            Some("de") => Self::De,
            Some("fr") if has("ca") => Self::FrCa,
            Some("fr") => Self::Fr,
            Some("pl") => Self::Pl,
            Some("uk") => Self::Uk,
            // A script beats a region: zh-Hans-HK is Simplified.
            Some("zh") if has("hans") => Self::ZhHans,
            Some("zh") if has("hant") || has("tw") || has("hk") || has("mo") => Self::ZhHant,
            Some("zh") => Self::ZhHans,
            _ => Self::En,
        }
    }
}

/// English until `set_lang` is called, so tests read English.
static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    Lang::ALL[usize::from(LANG.load(Ordering::Relaxed))]
}

/// A number of bytes, such as `1.4 GB`.
pub fn size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let n = bytes as f64;
    if n < KB {
        format!("{bytes} B")
    } else if n < KB * KB {
        format!("{:.0} KB", n / KB)
    } else if n < KB * KB * KB {
        format!("{:.0} MB", n / (KB * KB))
    } else {
        format!("{:.1} GB", n / (KB * KB * KB))
    }
}

/// Fixed text.
macro_rules! fixed {
    ($($name:ident: $en:literal, $hans:literal, $hant:literal, $ja:literal, $ko:literal,
        $es:literal, $ru:literal, $pt:literal, $el:literal,
        $de:literal, $fr:literal, $fr_ca:literal, $pl:literal, $uk:literal;)*) => {
        $(pub fn $name() -> &'static str {
            match lang() {
                Lang::En => $en,
                Lang::ZhHans => $hans,
                Lang::ZhHant => $hant,
                Lang::Ja => $ja,
                Lang::Ko => $ko,
                Lang::Es => $es,
                Lang::Ru => $ru,
                Lang::PtBr => $pt,
                Lang::El => $el,
                Lang::De => $de,
                Lang::Fr => $fr,
                Lang::FrCa => $fr_ca,
                Lang::Pl => $pl,
                Lang::Uk => $uk,
            }
        })*
        #[cfg(test)]
        const FIXED: &[[&str; 14]] =
            &[$([$en, $hans, $hant, $ja, $ko, $es, $ru, $pt, $el,
                $de, $fr, $fr_ca, $pl, $uk]),*];
    };
}

/// Text with values in it. `{s}` is an English plural ending, which the others leave out.
macro_rules! filled {
    ($($name:ident($($arg:ident: $ty:ty),+): $en:literal, $hans:literal, $hant:literal, $ja:literal, $ko:literal,
        $es:literal, $ru:literal, $pt:literal, $el:literal,
        $de:literal, $fr:literal, $fr_ca:literal, $pl:literal, $uk:literal;)*) => {
        $(pub fn $name($($arg: $ty),+) -> String {
            match lang() {
                Lang::En => format!($en),
                Lang::ZhHans => format!($hans),
                Lang::ZhHant => format!($hant),
                Lang::Ja => format!($ja),
                Lang::Ko => format!($ko),
                Lang::Es => format!($es),
                Lang::Ru => format!($ru),
                Lang::PtBr => format!($pt),
                Lang::El => format!($el),
                Lang::De => format!($de),
                Lang::Fr => format!($fr),
                Lang::FrCa => format!($fr_ca),
                Lang::Pl => format!($pl),
                Lang::Uk => format!($uk),
            }
        })*
        #[cfg(test)]
        const FILLED: &[[&str; 14]] =
            &[$([$en, $hans, $hant, $ja, $ko, $es, $ru, $pt, $el,
                $de, $fr, $fr_ca, $pl, $uk]),*];
    };
}

fixed! {
    clear_filter: "Clear the filter", "清除筛选", "清除篩選", "フィルターを消去", "필터 지우기",
        "Borrar el filtro", "Очистить фильтр", "Limpar o filtro", "Καθαρισμός φίλτρου",
        "Filter leeren", "Effacer le filtre", "Effacer le filtre", "Wyczyść filtr", "Очистити фільтр";
    mp_no_mods_on: "You have no mods turned on. You can join an unmodded host.", "你没有启用任何模组。可以加入未装模组的主机。", "你沒有啟用任何模組。可以加入未裝模組的主機。", "有効なMODはありません。MODなしのホストに参加できます。", "켜진 모드가 없습니다. 모드가 없는 호스트에 참가할 수 있습니다.",
        "No tienes ningún mod activado. Puedes unirte a un anfitrión sin mods.", "У вас нет включённых модов. Можно подключаться к хосту без модов.", "Você não tem nenhum mod ativado. Você pode entrar em um host sem mods.", "Δεν έχετε ενεργό κανένα mod. Μπορείτε να συνδεθείτε σε host χωρίς mod.",
        "Du hast keine Mods aktiviert. Du kannst einem Host ohne Mods beitreten.", "Vous n'avez aucun mod activé. Vous pouvez rejoindre un hôte sans mods.", "Vous n'avez aucun mod activé. Vous pouvez rejoindre un hôte sans mods.", "Nie masz włączonych modów. Możesz dołączyć do hosta bez modów.", "У вас немає увімкнених модів. Можна приєднатися до хоста без модів.";
    remove_from_mod: "Remove from mod…", "从模组中移除…", "從模組中移除…", "MODから削除…", "모드에서 제거…",
        "Quitar del mod…", "Убрать из мода…", "Remover do mod…", "Αφαίρεση από το mod…",
        "Aus Mod entfernen…", "Retirer du mod…", "Retirer du mod…", "Usuń z moda…", "Прибрати з мода…";
    remove_file_warning: "The file is deleted from the mod.", "该文件将从模组中删除。", "該檔案將從模組中刪除。", "このファイルはMODから削除されます。", "이 파일은 모드에서 삭제됩니다.",
        "El archivo se elimina del mod.", "Файл будет удалён из мода.", "O arquivo é excluído do mod.", "Το αρχείο διαγράφεται από το mod.",
        "Die Datei wird aus der Mod gelöscht.", "Le fichier est supprimé du mod.", "Le fichier est supprimé du mod.", "Plik zostanie usunięty z moda.", "Файл буде видалено з мода.";
    close_unsaved_q: "Close with unsaved changes?", "有未保存的更改，仍要关闭？", "有未儲存的變更，仍要關閉？", "未保存の変更がありますが閉じますか？", "저장하지 않은 변경이 있는데 닫을까요?",
        "¿Cerrar con cambios sin guardar?", "Закрыть с несохранёнными изменениями?", "Fechar com alterações não salvas?", "Κλείσιμο με μη αποθηκευμένες αλλαγές;",
        "Mit ungespeicherten Änderungen schließen?", "Fermer avec des modifications non enregistrées ?", "Fermer avec des modifications non enregistrées ?", "Zamknąć z niezapisanymi zmianami?", "Закрити з незбереженими змінами?";
    close_unsaved_warning: "Your unsaved Mod Editor and pilot changes will be lost.", "模组编辑器和驾驶员中未保存的更改将会丢失。", "模組編輯器和駕駛員中未儲存的變更將會遺失。", "MODエディターとパイロットの未保存の変更は失われます。", "모드 편집기와 파일럿의 저장하지 않은 변경 사항이 사라집니다.",
        "Se perderán los cambios sin guardar del editor de mods y de los pilotos.", "Несохранённые изменения в редакторе модов и у пилотов будут потеряны.", "As alterações não salvas do editor de mods e dos pilotos serão perdidas.", "Οι μη αποθηκευμένες αλλαγές στον επεξεργαστή mod και στους πιλότους θα χαθούν.",
        "Ungespeicherte Änderungen im Mod-Editor und an Piloten gehen verloren.", "Les modifications non enregistrées de l'éditeur de mods et des pilotes seront perdues.", "Les modifications non enregistrées de l'éditeur de mods et des pilotes seront perdues.", "Niezapisane zmiany w edytorze modów i u pilotów zostaną utracone.", "Незбережені зміни в редакторі модів і в пілотів буде втрачено.";
    close_without_saving: "Close without saving", "不保存并关闭", "不儲存並關閉", "保存せずに閉じる", "저장하지 않고 닫기",
        "Cerrar sin guardar", "Закрыть без сохранения", "Fechar sem salvar", "Κλείσιμο χωρίς αποθήκευση",
        "Ohne Speichern schließen", "Fermer sans enregistrer", "Fermer sans enregistrer", "Zamknij bez zapisywania", "Закрити без збереження";
    copying_mods: "Copying mods…", "正在复制模组…", "正在複製模組…", "MODをコピーしています…", "모드 복사 중…", "Copiando mods…", "Копируем моды…", "Copiando mods…", "Αντιγραφή mod…", "Mods werden kopiert…", "Copie des mods…", "Copie des mods…", "Kopiowanie modów…", "Копіюємо моди…";
    // The Multiplayer page.
    tab_multiplayer: "Multiplayer (experimental)", "联机（实验性）", "連線遊玩（實驗性）", "マルチプレイ（試験的）", "멀티플레이 (실험적)",
        "Multijugador (experimental)", "Мультиплеер (β)", "Multijogador (experimental)", "Πολλοί παίκτες (πειρ.)",
        "Mehrspieler (experimentell)", "Multijoueur (expérimental)", "Multijoueur (expérimental)", "Gra wieloosobowa (eksp.)", "Мережева гра (експ.)";
    mp_nothing: "Your enabled mods are all your own. You can join an unmodded host.", "已启用的模组都只影响你自己。可以加入未装模组的主机。", "已啟用的模組都只影響你自己。可以加入未裝模組的主機。", "有効なMODはすべて自分だけのものです。MODなしのホストに参加できます。", "켜진 모드는 모두 나에게만 적용됩니다. 모드가 없는 호스트에 참가할 수 있습니다.",
        "Los mods que tienes activos solo te afectan a ti. Puedes unirte a un anfitrión sin mods.", "Все включённые моды влияют только на вас. Можно подключаться к хосту без модов.", "Seus mods ativados afetam só você. Você pode entrar em um host sem mods.", "Τα ενεργά mod σας αφορούν μόνο εσάς. Μπορείτε να συνδεθείτε σε host χωρίς mod.",
        "Deine aktivierten Mods betreffen nur dich. Du kannst einem Host ohne Mods beitreten.", "Vos mods activés ne concernent que vous. Vous pouvez rejoindre un hôte sans mods.", "Vos mods activés ne concernent que vous. Vous pouvez rejoindre un hôte sans mods.", "Twoje włączone mody dotyczą tylko ciebie. Możesz dołączyć do hosta bez modów.", "Увімкнені моди стосуються лише вас. Можна приєднатися до хоста без модів.";
    mp_rule: "Everyone in a game needs the same data. Textures, clothing, research trees and replaced sounds are your own.", "同一局的所有人需要相同的数据。贴图、服装、研究树和替换的声音只影响自己。", "同一局的所有人需要相同的資料。貼圖、服裝、研究樹和替換的聲音只影響自己。", "同じゲームの全員に同じデータが必要です。テクスチャ、服装、研究ツリー、差し替えた音は自分だけのものです。", "같은 게임의 모두에게 같은 데이터가 필요합니다. 텍스처, 의상, 연구 트리, 교체한 소리는 나에게만 적용됩니다.",
        "Todos en la partida necesitan los mismos datos. Las texturas, la ropa, los árboles de investigación y los sonidos reemplazados son solo tuyos.", "Всем в игре нужны одинаковые данные. Текстуры, одежда, деревья исследований и заменённые звуки — только ваши.", "Todos na partida precisam dos mesmos dados. Texturas, roupas, árvores de pesquisa e sons substituídos são só seus.", "Όλοι στο παιχνίδι χρειάζονται τα ίδια δεδομένα. Οι υφές, τα ρούχα, τα δέντρα έρευνας και οι αντικατεστημένοι ήχοι αφορούν μόνο εσάς.",
        "Alle in einem Spiel brauchen dieselben Daten. Texturen, Kleidung, Forschungsbäume und ersetzte Sounds betreffen nur dich.", "Tous les joueurs d'une partie ont besoin des mêmes données. Les textures, les vêtements, les arbres de recherche et les sons remplacés ne concernent que vous.", "Tous les joueurs d'une partie ont besoin des mêmes données. Les textures, les vêtements, les arbres de recherche et les sons remplacés ne concernent que vous.", "Wszyscy w grze potrzebują tych samych danych. Tekstury, ubrania, drzewa badań i podmienione dźwięki są tylko twoje.", "Усім у грі потрібні однакові дані. Текстури, одяг, дерева досліджень і замінені звуки — лише ваші.";
    mp_compare_hint: "Ask the host to copy the list again after changing mods.", "主机更换模组后请让对方重新复制列表。", "主機更換模組後請讓對方重新複製清單。", "ホストがMODを変えたら、もう一度コピーしてもらってください。", "호스트가 모드를 바꾸면 목록을 다시 복사해 달라고 하세요.",
        "Pide al anfitrión que vuelva a copiar la lista después de cambiar mods.", "Попросите хоста снова скопировать список после изменения модов.", "Peça ao host para copiar a lista de novo depois de mudar os mods.", "Ζητήστε από τον host να αντιγράψει ξανά τη λίστα μετά από αλλαγές στα mod.",
        "Bitte den Host, die Liste nach Mod-Änderungen erneut zu kopieren.", "Demandez à l'hôte de recopier la liste après avoir changé de mods.", "Demandez à l'hôte de recopier la liste après avoir changé de mods.", "Po zmianie modów poproś hosta o ponowne skopiowanie listy.", "Після зміни модів попросіть хоста скопіювати список ще раз.";
    mp_copy: "Copy my list", "复制我的列表", "複製我的清單", "自分のリストをコピー", "내 목록 복사",
        "Copiar mi lista", "Копировать мой список", "Copiar minha lista", "Αντιγραφή της λίστας μου",
        "Meine Liste kopieren", "Copier ma liste", "Copier ma liste", "Kopiuj moją listę", "Копіювати мій список";
    mp_copied: "Copied your multiplayer list.", "已复制联机列表。", "已複製連線清單。", "マルチプレイ用リストをコピーしました。", "멀티플레이 목록을 복사했습니다.",
        "Se copió tu lista de multijugador.", "Ваш список для мультиплеера скопирован.", "Sua lista de multijogador foi copiada.", "Η λίστα πολλών παικτών αντιγράφηκε.",
        "Deine Mehrspieler-Liste wurde kopiert.", "Votre liste multijoueur a été copiée.", "Votre liste multijoueur a été copiée.", "Skopiowano twoją listę do gry wieloosobowej.", "Ваш список для мережевої гри скопійовано.";
    mp_compare: "Compare with a pasted list", "与粘贴的列表比较", "與貼上的清單比較", "貼り付けたリストと比較", "붙여넣은 목록과 비교",
        "Comparar con una lista pegada", "Сравнить со вставленным списком", "Comparar com uma lista colada", "Σύγκριση με επικολλημένη λίστα",
        "Mit eingefügter Liste vergleichen", "Comparer avec une liste collée", "Comparer avec une liste collée", "Porównaj z wklejoną listą", "Порівняти зі вставленим списком";
    mp_stop: "Stop comparing", "停止比较", "停止比較", "比較をやめる", "비교 끝내기",
        "Dejar de comparar", "Прекратить сравнение", "Parar de comparar", "Διακοπή σύγκρισης",
        "Vergleich beenden", "Arrêter la comparaison", "Arrêter la comparaison", "Zakończ porównywanie", "Припинити порівняння";
    mp_paste_here: "Paste the other player's list here", "在此粘贴对方的列表", "在此貼上對方的清單", "相手のリストをここに貼り付け", "상대의 목록을 여기에 붙여넣으세요",
        "Pega aquí la lista del otro jugador", "Вставьте сюда список другого игрока", "Cole aqui a lista do outro jogador", "Επικολλήστε εδώ τη λίστα του άλλου παίκτη",
        "Liste des anderen Spielers hier einfügen", "Collez ici la liste de l'autre joueur", "Collez ici la liste de l'autre joueur", "Wklej tutaj listę drugiego gracza", "Вставте сюди список іншого гравця";
    mp_not_a_list: "That is not a whole mod list. Ask the other player to use Copy my list.", "这不是完整的模组列表。请让对方使用“复制我的列表”。", "這不是完整的模組清單。請讓對方使用「複製我的清單」。", "完全なMODリストではありません。相手に「自分のリストをコピー」を使ってもらってください。", "온전한 모드 목록이 아닙니다. 상대에게 \"내 목록 복사\"를 사용해 달라고 하세요.",
        "Eso no es una lista de mods completa. Pide al otro jugador que use Copiar mi lista.", "Это не полный список модов. Попросите другого игрока нажать «Копировать мой список».", "Isso não é uma lista de mods completa. Peça ao outro jogador para usar Copiar minha lista.", "Αυτή δεν είναι ολόκληρη λίστα mod. Ζητήστε από τον άλλο παίκτη να χρησιμοποιήσει το «Αντιγραφή της λίστας μου».",
        "Das ist keine vollständige Mod-Liste. Bitte den anderen Spieler, „Meine Liste kopieren“ zu verwenden.", "Ce n'est pas une liste de mods complète. Demandez à l'autre joueur d'utiliser Copier ma liste.", "Ce n'est pas une liste de mods complète. Demandez à l'autre joueur d'utiliser Copier ma liste.", "To nie jest pełna lista modów. Poproś drugiego gracza o użycie „Kopiuj moją listę”.", "Це не повний список модів. Попросіть іншого гравця скористатися «Копіювати мій список».";
    mp_running: "The game is running. Restart it to apply your changes.", "游戏正在运行。重启游戏后更改才会生效。", "遊戲執行中。重新啟動遊戲後變更才會生效。", "ゲームが実行中です。変更を反映するには再起動してください。", "게임이 실행 중입니다. 변경을 적용하려면 다시 시작하세요.",
        "El juego está en marcha. Reinícialo para aplicar los cambios.", "Игра запущена. Перезапустите её, чтобы применить изменения.", "O jogo está aberto. Reinicie-o para aplicar as alterações.", "Το παιχνίδι εκτελείται. Επανεκκινήστε το για να εφαρμοστούν οι αλλαγές.",
        "Das Spiel läuft. Starte es neu, um deine Änderungen anzuwenden.", "Le jeu est en cours. Redémarrez-le pour appliquer vos changements.", "Le jeu est en cours. Redémarrez-le pour appliquer vos changements.", "Gra jest uruchomiona. Uruchom ją ponownie, aby zastosować zmiany.", "Гра запущена. Перезапустіть її, щоб застосувати зміни.";
    mp_reading: "Reading your mods…", "正在读取你的模组…", "正在讀取你的模組…", "MODを読み込んでいます…", "모드를 읽는 중…",
        "Leyendo tus mods…", "Читаем ваши моды…", "Lendo seus mods…", "Γίνεται ανάγνωση των mod σας…",
        "Deine Mods werden gelesen…", "Lecture de vos mods…", "Lecture de vos mods…", "Odczytywanie twoich modów…", "Читаємо ваші моди…";
    mp_reading_hint: "Only mods that changed are read again.", "只有发生变化的模组会重新读取。", "只有變更過的模組會重新讀取。", "変更されたMODだけを読み直します。", "변경된 모드만 다시 읽습니다.",
        "Solo se vuelven a leer los mods que han cambiado.", "Заново читаются только изменённые моды.", "Só os mods alterados são lidos de novo.", "Διαβάζονται ξανά μόνο τα mod που άλλαξαν.",
        "Nur geänderte Mods werden erneut gelesen.", "Seuls les mods modifiés sont relus.", "Seuls les mods modifiés sont relus.", "Ponownie odczytywane są tylko zmienione mody.", "Повторно читаються лише змінені моди.";
    mp_tick_hint: "A mod you have never used also needs ticking in the game's MODS menu, then a game restart.", "从未用过的模组还需要在游戏的 MODS 菜单中勾选，然后重启游戏。", "從未用過的模組還需要在遊戲的 MODS 選單中勾選，然後重新啟動遊戲。", "初めて使うMODは、ゲームのMODSメニューでもチェックを入れてから再起動してください。", "처음 쓰는 모드는 게임의 MODS 메뉴에서도 체크한 뒤 게임을 다시 시작해야 합니다.",
        "Un mod que nunca has usado también hay que marcarlo en el menú MODS del juego y reiniciar el juego.", "Мод, который вы ещё не использовали, нужно также отметить в меню MODS в игре и перезапустить игру.", "Um mod que você nunca usou também precisa ser marcado no menu MODS do jogo, e o jogo reiniciado.", "Ένα mod που δεν έχετε χρησιμοποιήσει ποτέ πρέπει να επιλεγεί και στο μενού MODS του παιχνιδιού και να γίνει επανεκκίνηση.",
        "Ein noch nie genutzter Mod muss auch im MODS-Menü des Spiels angehakt und das Spiel neu gestartet werden.", "Un mod jamais utilisé doit aussi être coché dans le menu MODS du jeu, puis le jeu redémarré.", "Un mod jamais utilisé doit aussi être coché dans le menu MODS du jeu, puis le jeu redémarré.", "Mod, którego nigdy nie używałeś, trzeba też zaznaczyć w menu MODS w grze, a potem uruchomić grę ponownie.", "Мод, яким ви ще не користувалися, треба також позначити в меню MODS у грі й перезапустити гру.";
    mp_actions: "Recommended actions", "建议操作", "建議操作", "推奨される対応", "권장 조치",
        "Acciones recomendadas", "Рекомендуемые действия", "Ações recomendadas", "Προτεινόμενες ενέργειες",
        "Empfohlene Schritte", "Actions recommandées", "Actions recommandées", "Zalecane działania", "Рекомендовані дії";
    mp_copy_actions: "Copy actions", "复制操作", "複製操作", "対応をコピー", "조치 복사",
        "Copiar acciones", "Копировать действия", "Copiar ações", "Αντιγραφή ενεργειών",
        "Schritte kopieren", "Copier les actions", "Copier les actions", "Kopiuj działania", "Копіювати дії";
    mp_actions_copied: "Copied the recommended actions.", "已复制建议操作。", "已複製建議操作。", "推奨される対応をコピーしました。", "권장 조치를 복사했습니다.",
        "Se copiaron las acciones recomendadas.", "Рекомендуемые действия скопированы.", "Ações recomendadas copiadas.", "Οι προτεινόμενες ενέργειες αντιγράφηκαν.",
        "Empfohlene Schritte wurden kopiert.", "Les actions recommandées ont été copiées.", "Les actions recommandées ont été copiées.", "Skopiowano zalecane działania.", "Рекомендовані дії скопійовано.";
    mp_no_guarantee: "Following these actions does not guarantee that you can connect. The game has the final say.", "按照这些操作处理并不保证能够联机，最终由游戏决定。", "依照這些操作處理並不保證能夠連線，最終由遊戲決定。", "この対応を行っても接続できるとは限りません。最終的にはゲームが判断します。", "이 조치를 따라도 접속이 보장되지는 않습니다. 최종 판단은 게임이 합니다.",
        "Seguir estas acciones no garantiza que puedas conectarte. El juego tiene la última palabra.", "Выполнение этих действий не гарантирует подключение. Последнее слово за игрой.", "Seguir estas ações não garante que você consiga se conectar. A palavra final é do jogo.", "Η εκτέλεση αυτών των ενεργειών δεν εγγυάται ότι θα συνδεθείτε. Τον τελευταίο λόγο έχει το παιχνίδι.",
        "Diese Schritte garantieren nicht, dass du dich verbinden kannst. Das letzte Wort hat das Spiel.", "Suivre ces actions ne garantit pas la connexion. Le jeu a le dernier mot.", "Suivre ces actions ne garantit pas la connexion. Le jeu a le dernier mot.", "Wykonanie tych działań nie gwarantuje połączenia. Ostatnie słowo należy do gry.", "Виконання цих дій не гарантує, що ви зможете під'єднатися. Останнє слово за грою.";
    mp_name: "Name", "名称", "名稱", "名前", "이름",
        "Nombre", "Название", "Nome", "Όνομα",
        "Name", "Nom", "Nom", "Nazwa", "Назва";
    mp_version: "Version", "版本", "版本", "バージョン", "버전",
        "Versión", "Версия", "Versão", "Έκδοση",
        "Version", "Version", "Version", "Wersja", "Версія";
    mp_code: "Code", "校验码", "校驗碼", "コード", "코드",
        "Código", "Код", "Código", "Κωδικός",
        "Code", "Code", "Code", "Kod", "Код";
    mp_files: "Files that count", "需要一致的文件", "需要一致的檔案", "一致が必要なファイル", "일치해야 하는 파일",
        "Archivos que cuentan", "Учитываемые файлы", "Arquivos que contam", "Αρχεία που μετράνε",
        "Relevante Dateien", "Fichiers qui comptent", "Fichiers qui comptent", "Pliki, które się liczą", "Файли, що враховуються";
    mp_yours: "Yours", "你的", "你的", "自分", "내 것",
        "Tuyo", "У вас", "Seu", "Δικό σας",
        "Deins", "Le vôtre", "Le vôtre", "Twoje", "У вас";
    mp_theirs: "Theirs", "对方的", "對方的", "相手", "상대 것",
        "Suyo", "У другого", "Dele", "Του άλλου",
        "Des anderen", "Le sien", "Le sien", "Jego", "В іншого";
    mp_difference: "Difference", "差异", "差異", "違い", "차이",
        "Diferencia", "Различие", "Diferença", "Διαφορά",
        "Unterschied", "Différence", "Différence", "Różnica", "Відмінність";
    mp_to_do: "What to do", "处理方法", "處理方法", "対処", "할 일",
        "Qué hacer", "Что делать", "O que fazer", "Τι να κάνετε",
        "Was zu tun ist", "Que faire", "Que faire", "Co zrobić", "Що робити";
    mp_same: "SAME", "相同", "相同", "同じ", "같음",
        "IGUAL", "СОВПАДАЕТ", "IGUAL", "ΙΔΙΟ",
        "GLEICH", "IDENTIQUE", "IDENTIQUE", "TAKI SAM", "ЗБІГАЄТЬСЯ";
    mp_mismatch: "DOESN'T MATCH", "不一致", "不一致", "不一致", "불일치",
        "NO COINCIDE", "НЕ СОВПАДАЕТ", "NÃO CONFERE", "ΔΕΝ ΤΑΙΡΙΑΖΕΙ",
        "ABWEICHEND", "DIFFÉRENT", "DIFFÉRENT", "NIE PASUJE", "НЕ ЗБІГАЄТЬСЯ";
    mp_get_file: "get it from them, drop it here", "向对方获取并拖到这里", "向對方取得並拖到這裡", "相手から入手してここにドロップ", "상대에게 받아 여기에 끌어 놓기",
        "pídeselo y suéltalo aquí", "возьмите у него и перетащите сюда", "peça a ele e solte aqui", "πάρτε το από τον άλλο και αφήστε το εδώ",
        "beim anderen holen und hier ablegen", "obtenez-le de lui et déposez-le ici", "obtenez-le de lui et déposez-le ici", "weź od niego i upuść tutaj", "візьміть у нього й перетягніть сюди";
    mp_get_their_copy: "get their copy", "获取对方的文件", "取得對方的檔案", "相手のファイルを入手", "상대의 파일 받기",
        "consigue su copia", "возьмите его копию", "pegue a cópia dele", "πάρτε το δικό του αντίγραφο",
        "seine Kopie holen", "prenez sa copie", "prenez sa copie", "weź jego kopię", "візьміть його копію";
    mp_tick_it: "tick it on the Mods tab", "在模组页勾选", "在模組分頁勾選", "MODタブでチェックを入れる", "모드 탭에서 체크",
        "márcalo en la pestaña Mods", "отметьте его на вкладке «Моды»", "marque na aba Mods", "επιλέξτε το στην καρτέλα Mod",
        "im Tab Mods anhaken", "cochez-le dans l'onglet Mods", "cochez-le dans l'onglet Mods", "zaznacz go na karcie Mody", "позначте його на вкладці «Моди»";
    mp_send_or_untick: "send it to them, or untick it", "发给对方，或取消勾选", "傳給對方，或取消勾選", "相手に送るか、チェックを外す", "상대에게 보내거나 체크 해제",
        "envíaselo o desmárcalo", "отправьте ему или снимите отметку", "envie a ele ou desmarque", "στείλτε το στον άλλο ή αποεπιλέξτε το",
        "dem anderen schicken oder abwählen", "envoyez-le-lui ou décochez-le", "envoyez-le-lui ou décochez-le", "wyślij mu lub odznacz", "надішліть йому або зніміть позначку";
    mp_see_warnings: "see the warnings above", "见上方警告", "見上方警告", "上の警告を参照", "위의 경고 확인",
        "mira las advertencias de arriba", "см. предупреждения выше", "veja os avisos acima", "δείτε τις προειδοποιήσεις πιο πάνω",
        "siehe Warnungen oben", "voir les avertissements ci-dessus", "voir les avertissements ci-dessus", "zobacz ostrzeżenia powyżej", "див. попередження вище";
    mp_not_installed: "not installed", "未安装", "未安裝", "未導入", "설치 안 됨",
        "no instalado", "не установлен", "não instalado", "δεν είναι εγκατεστημένο",
        "nicht installiert", "non installé", "non installé", "niezainstalowany", "не встановлено";
    mp_not_listed: "not listed", "不在列表中", "不在清單中", "リストにない", "목록에 없음",
        "no está en la lista", "нет в списке", "não listado", "δεν είναι στη λίστα",
        "nicht aufgeführt", "absent de la liste", "absent de la liste", "brak na liście", "немає в списку";
    // The override.cfg scripts in the side pane.
    script_mods_second_file: "No mod with code is in the game, because your override.cfg loads a second settings file.", "没有含代码的模组放入游戏，因为 override.cfg 会加载第二个设置文件。", "沒有含程式碼的模組放入遊戲，因為 override.cfg 會載入第二個設定檔。", "override.cfg が別の設定ファイルを読み込むため、コード入りMODはゲームに入っていません。", "override.cfg가 다른 설정 파일을 불러오므로 코드 포함 모드를 게임에 넣지 않았습니다.", "No hay ningún mod con código en el juego, porque tu override.cfg carga un segundo archivo de ajustes.", "Моды с кодом не добавлены в игру: ваш override.cfg загружает второй файл настроек.", "Nenhum mod com código está no jogo, porque seu override.cfg carrega um segundo arquivo de configurações.", "Κανένα mod με κώδικα δεν είναι στο παιχνίδι, γιατί το override.cfg σου φορτώνει δεύτερο αρχείο ρυθμίσεων.", "Kein Mod mit Code ist im Spiel, weil deine override.cfg eine zweite Einstellungsdatei lädt.", "Aucun mod avec code n'est dans le jeu, car votre override.cfg charge un second fichier de paramètres.", "Aucun mod avec code n'est dans le jeu, car votre override.cfg charge un second fichier de paramètres.", "Żaden mod z kodem nie jest w grze, bo twój override.cfg wczytuje drugi plik ustawień.", "Моди з кодом не додано до гри: ваш override.cfg завантажує другий файл налаштувань.";
    script_mods: "MODS WITH CODE", "含代码的模组", "含程式碼的模組", "コード入りMOD", "코드 포함 모드", "MODS CON CÓDIGO", "МОДЫ С КОДОМ", "MODS COM CÓDIGO", "MOD ΜΕ ΚΩΔΙΚΑ", "MODS MIT CODE", "MODS AVEC CODE", "MODS AVEC CODE", "MODY Z KODEM", "МОДИ З КОДОМ";
    badge_runs_code: "RUNS CODE", "运行代码", "執行程式碼", "コード実行", "코드 실행",
        "EJECUTA CÓDIGO", "ЗАПУСКАЕТ КОД", "EXECUTA CÓDIGO", "ΕΚΤΕΛΕΙ ΚΩΔΙΚΑ",
        "FÜHRT CODE AUS", "EXÉCUTE DU CODE", "EXÉCUTE DU CODE", "URUCHAMIA KOD", "ВИКОНУЄ КОД";
    badge_off: "OFF", "已关闭", "已關閉", "オフ", "꺼짐",
        "DESACTIVADO", "ВЫКЛ", "DESLIGADO", "ΑΝΕΝΕΡΓΟ",
        "AUS", "DÉSACTIVÉ", "DÉSACTIVÉ", "WYŁĄCZONY", "ВИМК";
    badge_built_in: "BUILT IN", "游戏内置", "遊戲內建", "本体内蔵", "게임 내장", "INCLUIDO", "ВСТРОЕН", "JÁ NO JOGO", "ΕΝΣΩΜΑΤΩΜΕΝΟ", "EINGEBAUT", "INTÉGRÉ", "INTÉGRÉ", "WBUDOWANY", "ВБУДОВАНО";
    badge_changed: "CHANGED", "已更改", "已變更", "変更あり", "변경됨",
        "CAMBIADO", "ИЗМЕНЁН", "ALTERADO", "ΑΛΛΑΞΕ",
        "GEÄNDERT", "MODIFIÉ", "MODIFIÉ", "ZMIENIONY", "ЗМІНЕНО";
    hint_scripts_on: "These scripts run with full access to your Windows account. The manager doesn't check them.", "这些脚本以你的 Windows 账户的完整权限运行。管理器不会检查它们。", "這些指令碼以你的 Windows 帳戶完整權限執行。管理員不會檢查它們。", "これらのスクリプトは、あなたの Windows アカウントのすべての権限で実行されます。マネージャーは内容を確認しません。", "이 스크립트는 Windows 계정의 모든 권한으로 실행됩니다. 관리자는 내용을 검사하지 않습니다.",
        "Estos scripts se ejecutan con acceso total a tu cuenta de Windows. El gestor no los revisa.", "Эти скрипты выполняются с полным доступом к вашей учётной записи Windows. Менеджер их не проверяет.", "Esses scripts são executados com acesso total à sua conta do Windows. O gerenciador não os verifica.", "Αυτά τα script εκτελούνται με πλήρη πρόσβαση στον λογαριασμό σας στα Windows. Ο διαχειριστής δεν τα ελέγχει.",
        "Diese Skripte laufen mit vollem Zugriff auf dein Windows-Konto. Der Manager prüft sie nicht.", "Ces scripts s'exécutent avec un accès complet à votre compte Windows. Le gestionnaire ne les vérifie pas.", "Ces scripts s'exécutent avec un accès complet à votre compte Windows. Le gestionnaire ne les vérifie pas.", "Te skrypty działają z pełnym dostępem do Twojego konta Windows. Menedżer ich nie sprawdza.", "Ці скрипти виконуються з повним доступом до вашого облікового запису Windows. Менеджер їх не перевіряє.";
    hint_scripts_off: "These scripts won't load. Their files are still in the game folder.", "这些脚本不会加载。它们的文件仍在游戏文件夹中。", "這些指令碼不會載入。它們的檔案仍在遊戲資料夾中。", "これらのスクリプトは読み込まれません。ファイルはゲームフォルダーに残っています。", "이 스크립트는 로드되지 않습니다. 파일은 게임 폴더에 그대로 있습니다.",
        "Estos scripts no se cargarán. Sus archivos siguen en la carpeta del juego.", "Эти скрипты не будут загружаться. Их файлы остаются в папке игры.", "Esses scripts não serão carregados. Os arquivos continuam na pasta do jogo.", "Αυτά τα script δεν θα φορτωθούν. Τα αρχεία τους βρίσκονται ακόμη στον φάκελο του παιχνιδιού.",
        "Diese Skripte werden nicht geladen. Ihre Dateien liegen weiterhin im Spielordner.", "Ces scripts ne seront pas chargés. Leurs fichiers sont toujours dans le dossier du jeu.", "Ces scripts ne seront pas chargés. Leurs fichiers sont toujours dans le dossier du jeu.", "Te skrypty nie zostaną wczytane. Ich pliki nadal są w folderze gry.", "Ці скрипти не завантажуватимуться. Їхні файли досі в теці гри.";
    script_dialog_access: "It can read, change and delete your files, and use the network. The manager and the game don't check what it does.", "它可以读取、修改和删除你的文件，并使用网络。管理器和游戏都不会检查它做什么。", "它可以讀取、修改和刪除你的檔案，並使用網路。管理員和遊戲都不會檢查它做什麼。", "ファイルの読み取り、変更、削除と、ネットワークの利用ができます。マネージャーもゲームも、その動作を確認しません。", "파일을 읽고, 바꾸고, 삭제할 수 있으며 네트워크를 사용할 수 있습니다. 관리자도 게임도 무엇을 하는지 검사하지 않습니다.",
        "Puede leer, modificar y borrar tus archivos, y usar la red. Ni el gestor ni el juego revisan lo que hace.", "Он может читать, изменять и удалять ваши файлы, а также пользоваться сетью. Ни менеджер, ни игра не проверяют, что он делает.", "Ele pode ler, alterar e excluir seus arquivos e usar a rede. Nem o gerenciador nem o jogo verificam o que ele faz.", "Μπορεί να διαβάζει, να αλλάζει και να διαγράφει τα αρχεία σας και να χρησιμοποιεί το δίκτυο. Ούτε ο διαχειριστής ούτε το παιχνίδι ελέγχουν τι κάνει.",
        "Es kann deine Dateien lesen, ändern und löschen und das Netzwerk nutzen. Weder der Manager noch das Spiel prüfen, was es tut.", "Il peut lire, modifier et supprimer vos fichiers, et utiliser le réseau. Ni le gestionnaire ni le jeu ne vérifient ce qu'il fait.", "Il peut lire, modifier et supprimer vos fichiers, et utiliser le réseau. Ni le gestionnaire ni le jeu ne vérifient ce qu'il fait.", "Może czytać, zmieniać i usuwać Twoje pliki oraz korzystać z sieci. Ani menedżer, ani gra nie sprawdzają, co robi.", "Він може читати, змінювати й видаляти ваші файли та користуватися мережею. Ні менеджер, ні гра не перевіряють, що він робить.";
    script_dialog_trust: "Only turn it on if you trust where you got it.", "只有在信任其来源时才开启。", "只有在信任其來源時才開啟。", "入手元を信頼できる場合にのみオンにしてください。", "받은 곳을 신뢰할 때만 켜세요.",
        "Actívalo solo si confías en el sitio de donde lo sacaste.", "Включайте его, только если доверяете источнику.", "Ative somente se você confia em onde o obteve.", "Ενεργοποιήστε το μόνο αν εμπιστεύεστε την πηγή του.",
        "Schalte es nur ein, wenn du der Quelle vertraust.", "Activez-le seulement si vous faites confiance à sa provenance.", "Activez-le seulement si vous faites confiance à sa provenance.", "Włącz go tylko, jeśli ufasz źródłu, z którego pochodzi.", "Вмикайте його, лише якщо довіряєте джерелу.";
    turn_on: "Turn on", "开启", "開啟", "オンにする", "켜기",
        "Activar", "Включить", "Ativar", "Ενεργοποίηση",
        "Einschalten", "Activer", "Activer", "Włącz", "Увімкнути";
    script_unfollowable: "The manager can't follow this file, so it can't switch this script, and one shown as running may not be. A box works when each line of override.cfg is a [section], a ; comment or a plain Name=\"res://path\" setting, the file has no BOM, and every line for the name loads a script from outside mods.", "管理器无法解析此文件的写法，因此无法切换此脚本，显示为运行的脚本也可能并未运行。仅当 override.cfg 的每一行都是 [分区]、; 注释或简单的 Name=\"res://path\" 设置、文件没有 BOM，且该名称的每一行都加载 mods 之外的脚本时，开关才可用。", "管理器無法解析此檔案的寫法，因此無法切換此指令碼，顯示為執行的指令碼也可能並未執行。僅當 override.cfg 的每一行都是 [區段]、; 註解或簡單的 Name=\"res://path\" 設定、檔案沒有 BOM，且該名稱的每一行都載入 mods 以外的指令碼時，開關才可用。", "このファイルの書き方を解釈できないため、このスクリプトは切り替えられません。実行と表示されていても実行されない場合があります。override.cfg の各行が [セクション]、; コメント、または単純な Name=\"res://path\" 形式の設定で、ファイルに BOM がなく、その名前のすべての行が mods の外のスクリプトを読み込むときにチェックボックスが使えます。", "이 파일의 작성 방식을 해석할 수 없어 이 스크립트를 켜고 끌 수 없으며, 실행으로 표시된 것이 실행되지 않을 수도 있습니다. override.cfg의 모든 줄이 [섹션], ; 주석 또는 단순한 Name=\"res://path\" 설정이고, 파일에 BOM이 없으며, 해당 이름의 모든 줄이 mods 밖의 스크립트를 불러올 때만 상자를 쓸 수 있습니다.",
        "El gestor no puede interpretar este archivo, así que no puede cambiar este script, y uno que figure en ejecución puede no estarlo. La casilla funciona cuando cada línea de override.cfg es una [sección], un comentario con ; o un ajuste simple Name=\"res://path\", el archivo no tiene BOM y todas las líneas de ese nombre cargan un script de fuera de mods.", "Менеджер не может разобрать этот файл, поэтому не может переключить этот скрипт, а показанный как запускаемый может не запускаться. Флажок работает, когда каждая строка override.cfg — это [раздел], комментарий с ; или простая настройка Name=\"res://path\", в файле нет BOM и все строки с этим именем загружают скрипт не из mods.", "O gerenciador não consegue interpretar este arquivo, então não pode alternar este script, e um mostrado como em execução pode não estar. A caixa funciona quando cada linha do override.cfg é uma [seção], um comentário com ; ou uma configuração simples Name=\"res://path\", o arquivo não tem BOM e todas as linhas desse nome carregam um script de fora de mods.", "Ο διαχειριστής δεν μπορεί να ερμηνεύσει αυτό το αρχείο, οπότε δεν μπορεί να αλλάξει αυτό το script, και όποιο φαίνεται να εκτελείται ίσως δεν εκτελείται. Το πλαίσιο λειτουργεί όταν κάθε γραμμή του override.cfg είναι [ενότητα], σχόλιο με ; ή απλή ρύθμιση Name=\"res://path\", το αρχείο δεν έχει BOM και όλες οι γραμμές αυτού του ονόματος φορτώνουν script εκτός του mods.",
        "Der Manager kann diese Datei nicht auswerten. Deshalb lässt sich dieses Skript nicht umschalten, und ein als laufend angezeigtes läuft vielleicht nicht. Das Kästchen funktioniert, wenn jede Zeile der override.cfg ein [Abschnitt], ein ;-Kommentar oder eine einfache Einstellung Name=\"res://path\" ist, die Datei kein BOM hat und jede Zeile dieses Namens ein Skript außerhalb von mods lädt.", "Le gestionnaire ne peut pas interpréter ce fichier. Il ne peut donc pas basculer ce script, et un script affiché comme actif ne l'est peut-être pas. La case fonctionne quand chaque ligne d'override.cfg est une [section], un commentaire ; ou un réglage simple Name=\"res://path\", que le fichier n'a pas de BOM et que chaque ligne de ce nom charge un script hors de mods.", "Le gestionnaire ne peut pas interpréter ce fichier. Il ne peut donc pas basculer ce script, et un script affiché comme actif ne l'est peut-être pas. La case fonctionne quand chaque ligne d'override.cfg est une [section], un commentaire ; ou un réglage simple Name=\"res://path\", que le fichier n'a pas de BOM et que chaque ligne de ce nom charge un script hors de mods.", "Menedżer nie potrafi odczytać tego pliku, więc nie może przełączyć tego skryptu, a pokazany jako uruchamiany może się nie uruchamiać. Pole działa, gdy każda linia override.cfg to [sekcja], komentarz ; lub proste ustawienie Name=\"res://path\", plik nie ma BOM, a każda linia tej nazwy wczytuje skrypt spoza mods.", "Менеджер не може розібрати цей файл, тому не може перемкнути цей скрипт, а показаний як запущений може не запускатися. Прапорець працює, коли кожен рядок override.cfg — це [розділ], коментар із ; або просте налаштування Name=\"res://path\", файл не має BOM і всі рядки з цим ім'ям завантажують скрипт не з mods.";
    xinba_untick: "Game 0.8.0 has Xinba's mod built in. Untick this one, then press Launch. Your research and money carry over.", "游戏 0.8.0 已内置 Xinba 的模组。取消勾选此模组，然后点击“启动游戏”。你的研究和资金会保留。", "遊戲 0.8.0 已內建 Xinba 的模組。取消勾選此模組，然後按「啟動遊戲」。你的研究和資金會保留。", "ゲーム 0.8.0 には Xinba のMODが内蔵されています。このMODのチェックを外してから「ゲーム起動」を押してください。研究と資金は引き継がれます。", "게임 0.8.0에는 Xinba의 모드가 내장되어 있습니다. 이 모드의 체크를 해제한 다음 '게임 실행'을 누르세요. 연구와 자금은 그대로 이어집니다.", "El juego 0.8.0 trae el mod de Xinba incluido. Desmarca este y pulsa Iniciar. Tu investigación y tu dinero se conservan.", "В игру 0.8.0 встроен мод Xinba. Снимите флажок с этого мода и нажмите «Запустить». Ваши исследования и деньги сохранятся.", "O jogo 0.8.0 já traz o mod do Xinba. Desmarque este e pressione Iniciar. Sua pesquisa e seu dinheiro são mantidos.", "Το παιχνίδι 0.8.0 έχει ενσωματωμένο το mod του Xinba. Αποεπιλέξτε αυτό και πατήστε Εκκίνηση. Η έρευνα και τα χρήματά σας διατηρούνται.", "In Spiel 0.8.0 ist der Mod von Xinba eingebaut. Entferne hier das Häkchen und drücke dann Starten. Forschung und Geld bleiben erhalten.", "Le jeu 0.8.0 intègre le mod de Xinba. Décochez celui-ci, puis appuyez sur Lancer. Vos recherches et votre argent sont conservés.", "Le jeu 0.8.0 intègre le mod de Xinba. Décochez celui-ci, puis appuyez sur Démarrer. Vos recherches et votre argent sont conservés.", "Gra 0.8.0 ma wbudowany mod Xinby. Odznacz ten mod i naciśnij Uruchom. Twoje badania i pieniądze zostaną zachowane.", "У грі 0.8.0 мод Xinba вже вбудований. Зніміть позначку з цього мода й натисніть «Запустити». Ваші дослідження та гроші збережуться.";
    xinba_by_hand: "Game 0.8.0 has Xinba's mod built in. Take its line out of override.cfg by hand, then press Launch.", "游戏 0.8.0 已内置 Xinba 的模组。请手动从 override.cfg 中删除它的那一行，然后点击“启动游戏”。", "遊戲 0.8.0 已內建 Xinba 的模組。請手動從 override.cfg 中刪除它的那一行，然後按「啟動遊戲」。", "ゲーム 0.8.0 には Xinba のMODが内蔵されています。override.cfg からこのMODの行を手動で削除してから「ゲーム起動」を押してください。", "게임 0.8.0에는 Xinba의 모드가 내장되어 있습니다. override.cfg에서 이 모드의 줄을 직접 지운 다음 '게임 실행'을 누르세요.", "El juego 0.8.0 trae el mod de Xinba incluido. Quita a mano su línea de override.cfg y pulsa Iniciar.", "В игру 0.8.0 встроен мод Xinba. Удалите его строку из override.cfg вручную и нажмите «Запустить».", "O jogo 0.8.0 já traz o mod do Xinba. Remova a linha dele do override.cfg à mão e pressione Iniciar.", "Το παιχνίδι 0.8.0 έχει ενσωματωμένο το mod του Xinba. Βγάλτε με το χέρι τη γραμμή του από το override.cfg και πατήστε Εκκίνηση.", "In Spiel 0.8.0 ist der Mod von Xinba eingebaut. Lösche seine Zeile von Hand aus der override.cfg und drücke dann Starten.", "Le jeu 0.8.0 intègre le mod de Xinba. Retirez sa ligne d'override.cfg à la main, puis appuyez sur Lancer.", "Le jeu 0.8.0 intègre le mod de Xinba. Retirez sa ligne d'override.cfg à la main, puis appuyez sur Démarrer.", "Gra 0.8.0 ma wbudowany mod Xinby. Usuń ręcznie jego linię z override.cfg i naciśnij Uruchom.", "У грі 0.8.0 мод Xinba вже вбудований. Приберіть його рядок з override.cfg вручну й натисніть «Запустити».";
    xinba_packs: "Game 0.8.0 keeps its built-in copy of Xinba's mod off while any mod with an ID starting ndiv_ is on. Type ndiv_ in the filter box (All fields), press Select all, then Disable, then Launch.", "只要启用了任何 ID 以 ndiv_ 开头的模组，游戏 0.8.0 就会关闭内置版本。在筛选框（所有字段）中输入 ndiv_，依次点击“全选”和“停用”，然后点击“启动游戏”。", "只要啟用了任何 ID 以 ndiv_ 開頭的模組，遊戲 0.8.0 就會關閉內建版本。在篩選框（所有欄位）中輸入 ndiv_，依序按「全選」和「停用」，然後按「啟動遊戲」。", "ゲーム 0.8.0 は、ID が ndiv_ で始まるMODが一つでも有効な間、Xinba のMODの内蔵版をオフにします。絞り込み欄（すべての項目）に ndiv_ と入力し、「すべて選択」、「無効にする」の順に押してから「ゲーム起動」を押してください。", "ID가 ndiv_로 시작하는 모드가 하나라도 켜져 있으면 게임 0.8.0은 Xinba 모드의 내장판을 끕니다. 필터 상자(모든 필드)에 ndiv_를 입력하고 '모두 선택', '비활성화'를 차례로 누른 다음 '게임 실행'을 누르세요.", "El juego 0.8.0 mantiene desactivado el mod de Xinba incluido mientras esté activo algún mod cuyo ID empiece por ndiv_. Escribe ndiv_ en el filtro (Todos los campos), pulsa Seleccionar todo, luego Desactivar y después Iniciar.", "Игра 0.8.0 держит встроенный мод Xinba выключенным, пока включён хотя бы один мод с ID, начинающимся на ndiv_. Введите ndiv_ в поле фильтра (Все поля), нажмите «Выбрать все», затем «Отключить», затем «Запустить».", "O jogo 0.8.0 mantém desativado o mod do Xinba que já vem nele enquanto houver ativado algum mod com ID começando por ndiv_. Digite ndiv_ no filtro (Todos os campos), pressione Selecionar tudo, depois Desativar e depois Iniciar.", "Το παιχνίδι 0.8.0 κρατά ανενεργό το ενσωματωμένο mod του Xinba όσο είναι ενεργό κάποιο mod με ID που αρχίζει με ndiv_. Γράψτε ndiv_ στο φίλτρο (Όλα τα πεδία), πατήστε Επιλογή όλων, μετά Απενεργοποίηση και μετά Εκκίνηση.", "Spiel 0.8.0 lässt den eingebauten Mod von Xinba aus, solange ein Mod aktiv ist, dessen ID mit ndiv_ beginnt. Gib ndiv_ ins Filterfeld ein (Alle Felder), drücke Alle auswählen, dann Deaktivieren und dann Starten.", "Le jeu 0.8.0 laisse le mod intégré de Xinba désactivé tant qu'un mod dont l'ID commence par ndiv_ est activé. Saisissez ndiv_ dans le filtre (Tous les champs), appuyez sur Tout sélectionner, puis Désactiver, puis Lancer.", "Le jeu 0.8.0 laisse le mod intégré de Xinba désactivé tant qu'un mod dont l'ID commence par ndiv_ est activé. Saisissez ndiv_ dans le filtre (Tous les champs), appuyez sur Tout sélectionner, puis Désactiver, puis Démarrer.", "Gra 0.8.0 nie włącza wbudowanego moda Xinby, dopóki jest włączony którykolwiek mod o ID zaczynającym się od ndiv_. Wpisz ndiv_ w polu filtra (Wszystkie pola), naciśnij Zaznacz wszystko, potem Wyłącz, a potem Uruchom.", "Гра 0.8.0 тримає вбудований мод Xinba вимкненим, доки увімкнено хоч один мод з ID, що починається на ndiv_. Введіть ndiv_ у поле фільтра (Усі поля), натисніть «Вибрати все», потім «Вимкнути», потім «Запустити».";
    running_no_script_change: "The game is running. Close it to change which scripts load.", "游戏正在运行。请关闭游戏后再更改要加载的脚本。", "遊戲執行中。請關閉遊戲後再變更要載入的指令碼。", "ゲームが実行中です。読み込むスクリプトを変更するにはゲームを閉じてください。", "게임이 실행 중입니다. 로드할 스크립트를 바꾸려면 게임을 닫으세요.",
        "El juego está en marcha. Ciérralo para cambiar qué scripts se cargan.", "Игра запущена. Закройте её, чтобы изменить, какие скрипты загружаются.", "O jogo está em execução. Feche-o para mudar quais scripts são carregados.", "Το παιχνίδι εκτελείται. Κλείστε το για να αλλάξετε ποια script φορτώνονται.",
        "Das Spiel läuft. Schließe es, um zu ändern, welche Skripte geladen werden.", "Le jeu est en cours d'exécution. Fermez-le pour changer les scripts chargés.", "Le jeu est en cours d'exécution. Fermez-le pour changer les scripts chargés.", "Gra jest uruchomiona. Zamknij ją, aby zmienić wczytywane skrypty.", "Гра запущена. Закрийте її, щоб змінити, які скрипти завантажуються.";
    override_changed: "override.cfg changed on disk, so nothing was written. The list has been read again.", "override.cfg 在磁盘上已更改，因此未写入任何内容。列表已重新读取。", "override.cfg 在磁碟上已變更，因此未寫入任何內容。清單已重新讀取。", "override.cfg がディスク上で変更されたため、何も書き込んでいません。一覧を読み直しました。", "디스크의 override.cfg가 바뀌어 아무것도 쓰지 않았습니다. 목록을 다시 읽었습니다.",
        "override.cfg ha cambiado en el disco, así que no se ha escrito nada. La lista se ha vuelto a leer.", "Файл override.cfg изменился на диске, поэтому ничего не записано. Список прочитан заново.", "O override.cfg mudou no disco, então nada foi gravado. A lista foi lida novamente.", "Το override.cfg άλλαξε στον δίσκο, οπότε δεν γράφτηκε τίποτα. Η λίστα διαβάστηκε ξανά.",
        "override.cfg wurde auf der Festplatte geändert, daher wurde nichts geschrieben. Die Liste wurde neu eingelesen.", "override.cfg a changé sur le disque, rien n'a donc été écrit. La liste a été relue.", "override.cfg a changé sur le disque, rien n'a donc été écrit. La liste a été relue.", "Plik override.cfg zmienił się na dysku, więc nic nie zapisano. Lista została wczytana ponownie.", "Файл override.cfg змінився на диску, тому нічого не записано. Список прочитано знову.";
    override_read_only: "override.cfg is read-only, so nothing was written.", "override.cfg 是只读的，因此未写入任何内容。", "override.cfg 為唯讀，因此未寫入任何內容。", "override.cfg は読み取り専用のため、何も書き込んでいません。", "override.cfg가 읽기 전용이라 아무것도 쓰지 않았습니다.",
        "override.cfg es de solo lectura, así que no se ha escrito nada.", "Файл override.cfg доступен только для чтения, поэтому ничего не записано.", "O override.cfg é somente leitura, então nada foi gravado.", "Το override.cfg είναι μόνο για ανάγνωση, οπότε δεν γράφτηκε τίποτα.",
        "override.cfg ist schreibgeschützt, daher wurde nichts geschrieben.", "override.cfg est en lecture seule, rien n'a donc été écrit.", "override.cfg est en lecture seule, rien n'a donc été écrit.", "Plik override.cfg jest tylko do odczytu, więc nic nie zapisano.", "Файл override.cfg доступний лише для читання, тому нічого не записано.";
    // The research tree page.
    badge_research: "RESEARCH", "研发", "研發", "研究", "연구",
        "INVESTIGACIÓN", "ИССЛЕДОВАНИЯ", "PESQUISA", "ΕΡΕΥΝΑ",
        "FORSCHUNG", "RECHERCHE", "RECHERCHE", "BADANIA", "ДОСЛІДЖЕННЯ";
    add_research: "Research tree", "研发树", "研發樹", "研究ツリー", "연구 트리",
        "Árbol de investigación", "Дерево исследований", "Árvore de pesquisa", "Δέντρο έρευνας",
        "Forschungsbaum", "Arbre de recherche", "Arbre de recherche", "Drzewo badań", "Дерево досліджень";
    points_card: "POINTS", "点数", "點數", "ポイント", "포인트",
        "PUNTOS", "ОЧКИ", "PONTOS", "ΠΟΝΤΟΙ",
        "PUNKTE", "POINTS", "POINTS", "PUNKTY", "ОЧКИ";
    earn_card: "EARNED FROM SORTIES", "出击所得", "出擊所得", "出撃で獲得", "출격 보상",
        "GANADOS EN SALIDAS", "ЗА ВЫЛЕТЫ", "GANHOS EM SURTIDAS", "ΑΠΟ ΕΞΟΔΟΥΣ",
        "DURCH EINSÄTZE", "GAGNÉS EN SORTIE", "GAGNÉS EN SORTIE", "ZDOBYWANE W WYLOTACH", "ЗА ВИЛЬОТИ";
    nodes_card: "RESEARCH NODES", "研发节点", "研發節點", "研究ノード", "연구 노드",
        "NODOS DE INVESTIGACIÓN", "УЗЛЫ ИССЛЕДОВАНИЙ", "NÓS DE PESQUISA", "ΚΟΜΒΟΙ ΕΡΕΥΝΑΣ",
        "FORSCHUNGSKNOTEN", "NŒUDS DE RECHERCHE", "NŒUDS DE RECHERCHE", "WĘZŁY BADAŃ", "ВУЗЛИ ДОСЛІДЖЕНЬ";
    points_own: "These points are this mod's own. The game has none.", "这些点数属于本模组。游戏本身没有任何点数。", "這些點數屬於本模組。遊戲本身沒有任何點數。", "これらのポイントはこのMOD独自のものです。ゲーム本体にはありません。", "이 포인트는 이 모드의 것입니다. 게임 자체에는 포인트가 없습니다.",
        "Estos puntos son propios de este mod. El juego no los tiene.", "Эти очки принадлежат только этому моду. В игре их нет.", "Estes pontos são deste mod. O jogo não os tem.", "Αυτοί οι πόντοι είναι του συγκεκριμένου mod. Το παιχνίδι δεν τους έχει.",
        "Diese Punkte gehören zu diesem Mod. Das Spiel kennt sie nicht.", "Ces points sont propres à ce mod. Le jeu n'en a pas.", "Ces points sont propres à ce mod. Le jeu n'en a pas.", "Te punkty należą tylko do tego moda. W grze ich nie ma.", "Ці очки належать лише цьому моду. У грі їх немає.";
    points_name: "Points", "点数", "點數", "ポイント", "포인트",
        "Puntos", "Очки", "Pontos", "Πόντοι",
        "Punkte", "Points", "Points", "Punkty", "Очки";
    short_name: "Short name", "简称", "簡稱", "略称", "줄임 이름",
        "Nombre corto", "Краткое название", "Nome curto", "Σύντομο όνομα",
        "Kurzname", "Nom court", "Nom court", "Krótka nazwa", "Коротка назва";
    short_name_help: "The game shows this on costs. Up to 4 letters.", "游戏在费用上显示此名称。最多 4 个字母。", "遊戲在費用上顯示此名稱。最多 4 個字母。", "ゲームはコストにこの名前を表示します。4文字までです。", "게임이 비용에 표시하는 이름입니다. 최대 4자입니다.",
        "El juego lo muestra en los costes. Hasta 4 letras.", "Игра показывает его в ценах. До 4 букв.", "O jogo mostra isso nos custos. Até 4 letras.", "Το παιχνίδι το εμφανίζει στα κόστη. Έως 4 γράμματα.",
        "Das Spiel zeigt ihn bei Kosten. Bis zu 4 Buchstaben.", "Le jeu l'affiche sur les coûts. 4 lettres au plus.", "Le jeu l'affiche sur les coûts. 4 lettres au plus.", "Gra pokazuje ją przy kosztach. Do 4 liter.", "Гра показує її в цінах. До 4 літер.";
    points_start: "Start", "初始值", "初始值", "初期値", "시작값",
        "Inicio", "Начальный запас", "Inicial", "Αρχικοί",
        "Start", "Départ", "Départ", "Na start", "Початковий запас";
    points_start_help: "What a player has before their first sortie with the mod.", "玩家首次带此模组出击前持有的数量。", "玩家首次帶此模組出擊前持有的數量。", "このMODで最初に出撃する前の所持量です。", "이 모드로 처음 출격하기 전에 가진 양입니다.",
        "Lo que tiene un jugador antes de su primera salida con el mod.", "Сколько у игрока до первого вылета с модом.", "O que o jogador tem antes da primeira surtida com o mod.", "Όσα έχει ο παίκτης πριν από την πρώτη έξοδο με το mod.",
        "Was ein Spieler vor seinem ersten Einsatz mit dem Mod hat.", "Ce qu'un joueur possède avant sa première sortie avec le mod.", "Ce qu'un joueur possède avant sa première sortie avec le mod.", "Ile ma gracz przed pierwszym wylotem z modem.", "Скільки гравець має до першого вильоту з модом.";
    points_cap: "Most held", "持有上限", "持有上限", "所持上限", "최대 보유",
        "Máximo acumulable", "Предел запаса", "Máximo acumulado", "Μέγιστο απόθεμα",
        "Höchstbestand", "Maximum détenu", "Maximum détenu", "Maksymalny zapas", "Найбільший запас";
    add_points: "Add points", "添加点数", "新增點數", "ポイントを追加", "포인트 추가",
        "Añadir puntos", "Добавить очки", "Adicionar pontos", "Προσθήκη πόντων",
        "Punkte hinzufügen", "Ajouter des points", "Ajouter des points", "Dodaj punkty", "Додати очки";
    earn_none: "Add points first.", "请先添加点数。", "請先新增點數。", "先にポイントを追加してください。", "먼저 포인트를 추가하세요.",
        "Añade puntos primero.", "Сначала добавьте очки.", "Adicione pontos primeiro.", "Προσθέστε πρώτα πόντους.",
        "Füge zuerst Punkte hinzu.", "Ajoutez d'abord des points.", "Ajoutez d'abord des points.", "Najpierw dodaj punkty.", "Спершу додайте очки.";
    earn_sortie: "Each sortie", "每次出击", "每次出擊", "出撃ごと", "출격마다",
        "Cada salida", "За каждый вылет", "Cada surtida", "Κάθε έξοδος",
        "Jeder Einsatz", "Chaque sortie", "Chaque sortie", "Każdy wylot", "Кожен виліт";
    earn_victory: "Victory", "胜利", "勝利", "勝利", "승리",
        "Victoria", "Победа", "Vitória", "Νίκη",
        "Sieg", "Victoire", "Victoire", "Zwycięstwo", "Перемога";
    earn_pyrrhic: "Pyrrhic victory", "惨胜", "慘勝", "辛勝", "상처뿐인 승리",
        "Victoria pírrica", "Пиррова победа", "Vitória pírrica", "Πύρρειος νίκη",
        "Pyrrhussieg", "Victoire à la Pyrrhus", "Victoire à la Pyrrhus", "Pyrrusowe zwycięstwo", "Піррова перемога";
    earn_outcome_help: "Extra points by how the sortie ended. A Pyrrhic victory is a costly win.", "按出击结果追加的点数。惨胜指代价惨重的胜利。", "依出擊結果追加的點數。慘勝指代價慘重的勝利。", "出撃の結果に応じた追加ポイントです。辛勝は損害の大きい勝利です。", "출격 결과에 따른 추가 포인트입니다. 상처뿐인 승리는 피해가 큰 승리입니다.",
        "Puntos extra según cómo acabó la salida. Una victoria pírrica es una victoria costosa.", "Дополнительные очки по итогу вылета. Пиррова победа — победа дорогой ценой.", "Pontos extras conforme o fim da surtida. Uma vitória pírrica é uma vitória custosa.", "Επιπλέον πόντοι ανάλογα με την έκβαση της εξόδου. Πύρρειος νίκη είναι μια ακριβοπληρωμένη νίκη.",
        "Zusatzpunkte je nach Ausgang des Einsatzes. Ein Pyrrhussieg ist ein teuer erkaufter Sieg.", "Points en plus selon l'issue de la sortie. Une victoire à la Pyrrhus coûte cher.", "Points en plus selon l'issue de la sortie. Une victoire à la Pyrrhus coûte cher.", "Dodatkowe punkty zależnie od wyniku wylotu. Pyrrusowe zwycięstwo to wygrana wielkim kosztem.", "Додаткові очки за підсумком вильоту. Піррова перемога — це перемога дорогою ціною.";
    earn_grade_help: "Extra points by the sortie's final grade.", "按出击最终评级追加的点数。", "依出擊最終評級追加的點數。", "出撃の最終評価に応じた追加ポイントです。", "출격 최종 등급에 따른 추가 포인트입니다.",
        "Puntos extra según la nota final de la salida.", "Дополнительные очки по итоговой оценке вылета.", "Pontos extras pela nota final da surtida.", "Επιπλέον πόντοι ανάλογα με την τελική βαθμολογία της εξόδου.",
        "Zusatzpunkte je nach Endnote des Einsatzes.", "Points en plus selon la note finale de la sortie.", "Points en plus selon la note finale de la sortie.", "Dodatkowe punkty za końcową ocenę wylotu.", "Додаткові очки за підсумковою оцінкою вильоту.";
    earn_kill: "Each BETA kill", "每击杀一只 BETA", "每擊殺一隻 BETA", "BETA撃破ごと", "BETA 처치마다",
        "Cada BETA abatido", "За каждого убитого БЕТА", "Cada BETA abatido", "Κάθε εξόντωση BETA",
        "Jeder BETA-Abschuss", "Chaque BETA abattu", "Chaque BETA abattu", "Każdy zabity BETA", "За кожного вбитого BETA";
    earn_max: "Most per sortie", "单次出击上限", "單次出擊上限", "1出撃の上限", "출격당 최대",
        "Máximo por salida", "Максимум за вылет", "Máximo por surtida", "Μέγιστο ανά έξοδο",
        "Maximum pro Einsatz", "Maximum par sortie", "Maximum par sortie", "Maksimum na wylot", "Максимум за виліт";
    earn_max_help: "0 means no limit.", "0 表示无上限。", "0 表示無上限。", "0は上限なしです。", "0은 제한 없음입니다.",
        "0 significa sin límite.", "0 — без ограничения.", "0 significa sem limite.", "Το 0 σημαίνει χωρίς όριο.",
        "0 bedeutet unbegrenzt.", "0 signifie sans limite.", "0 signifie sans limite.", "0 oznacza brak limitu.", "0 означає без обмеження.";
    earn_more: "Kills by class, missions", "按种类击杀、任务", "按種類擊殺、任務", "種類別撃破、任務", "종류별 처치, 임무",
        "Bajas por clase, misiones", "Убийства по классам, миссии", "Abates por classe, missões", "Εξοντώσεις ανά κλάση, αποστολές",
        "Abschüsse je Klasse, Missionen", "Éliminations par classe, missions", "Éliminations par classe, missions", "Zabicia według klas, misje", "Убивства за класами, місії";
    earn_withdrawn: "Withdrawn", "撤退", "撤退", "撤退", "철수",
        "Retirada", "Отход", "Retirada", "Αποχώρηση",
        "Rückzug", "Repli", "Repli", "Wycofanie", "Відхід";
    earn_total_loss: "Total loss", "全军覆没", "全軍覆沒", "全滅", "전멸",
        "Pérdida total", "Полные потери", "Perda total", "Ολική απώλεια",
        "Totalverlust", "Perte totale", "Perte totale", "Całkowita strata", "Повна втрата";
    class_fort: "Fort-class", "要塞级", "要塞級", "要塞級", "요새급",
        "Clase Fort", "Класс Fort", "Classe Fort", "Κλάση Fort",
        "Fort-Klasse", "Classe Fort", "Classe Fort", "Klasa Fort", "Клас Fort";
    class_heavy_laser: "Heavy laser-class", "重光线级", "重光線級", "重光線級", "중광선급",
        "Clase Heavy Laser", "Класс Heavy Laser", "Classe Heavy Laser", "Κλάση Heavy Laser",
        "Heavy-Laser-Klasse", "Classe Heavy Laser", "Classe Heavy Laser", "Klasa Heavy Laser", "Клас Heavy Laser";
    class_reaver: "Reaver-class", "Reaver 级", "Reaver 級", "Reaver級", "Reaver급",
        "Clase Reaver", "Класс Reaver", "Classe Reaver", "Κλάση Reaver",
        "Reaver-Klasse", "Classe Reaver", "Classe Reaver", "Klasa Reaver", "Клас Reaver";
    class_big: "Big-class", "Big 级", "Big 級", "Big級", "Big급",
        "Clase Big", "Класс Big", "Classe Big", "Κλάση Big",
        "Big-Klasse", "Classe Big", "Classe Big", "Klasa Big", "Клас Big";
    blade_kills: "Blade kills", "近战击杀", "近戰擊殺", "ブレード撃破", "도검 처치",
        "Bajas con hoja", "Убийства клинком", "Abates com lâmina", "Εξοντώσεις με λεπίδα",
        "Klingenabschüsse", "Éliminations à la lame", "Éliminations à la lame", "Zabicia ostrzem", "Убивства клинком";
    node_name: "Name", "名称", "名稱", "名前", "이름",
        "Nombre", "Название", "Nome", "Όνομα",
        "Name", "Nom", "Nom", "Nazwa", "Назва";
    node_desc: "Description", "说明", "說明", "説明", "설명",
        "Descripción", "Описание", "Descrição", "Περιγραφή",
        "Beschreibung", "Description", "Description", "Opis", "Опис";
    node_cost: "Cost", "费用", "費用", "コスト", "비용",
        "Coste", "Цена", "Custo", "Κόστος",
        "Kosten", "Coût", "Coût", "Koszt", "Ціна";
    node_needs: "Needs", "前置", "前置", "前提", "선행",
        "Requiere", "Требует", "Requer", "Απαιτεί",
        "Benötigt", "Nécessite", "Nécessite", "Wymaga", "Потребує";
    node_unlocks: "Unlocks", "解锁", "解鎖", "解禁", "해금",
        "Desbloquea", "Открывает", "Desbloqueia", "Ξεκλειδώνει",
        "Schaltet frei", "Débloque", "Débloque", "Odblokowuje", "Відкриває";
    add_node: "Add node", "添加节点", "新增節點", "ノードを追加", "노드 추가",
        "Añadir nodo", "Добавить узел", "Adicionar nó", "Προσθήκη κόμβου",
        "Knoten hinzufügen", "Ajouter un nœud", "Ajouter un nœud", "Dodaj węzeł", "Додати вузол";
    add_cost: "Add cost", "添加费用", "新增費用", "コストを追加", "비용 추가",
        "Añadir coste", "Добавить цену", "Adicionar custo", "Προσθήκη κόστους",
        "Kosten hinzufügen", "Ajouter un coût", "Ajouter un coût", "Dodaj koszt", "Додати ціну";
    add_to_needs: "Add to Needs", "添加到依赖", "加入相依", "依存に追加", "필요 목록에 추가",
        "Añadir a Requiere", "Добавить в «Требует»", "Adicionar a Requer", "Προσθήκη στο «Απαιτεί»",
        "Zu „Benötigt“ hinzufügen", "Ajouter à Nécessite", "Ajouter à Nécessite", "Dodaj do „Wymaga”", "Додати до «Потребує»";
    research_multiplayer: "Players don't need the same research trees. Items a tree locks are separate files, which they do need.", "玩家不需要相同的研发树。研发树锁定的装备是单独的文件，这些文件需要一致。", "玩家不需要相同的研發樹。研發樹鎖定的裝備是單獨的檔案，這些檔案需要一致。", "研究ツリーは全員同じでなくてもかまいません。ツリーが解禁する装備は別のファイルで、そちらは全員に必要です。", "연구 트리는 서로 같지 않아도 됩니다. 트리가 잠그는 장비는 별도 파일이며, 그 파일은 모두에게 필요합니다.",
        "Los jugadores no necesitan los mismos árboles de investigación. Los objetos que un árbol bloquea son archivos aparte, y esos sí los necesitan.", "Деревья исследований у игроков могут различаться. Предметы, которые блокирует дерево, — отдельные файлы, и они нужны всем.", "Os jogadores não precisam das mesmas árvores de pesquisa. Os itens que uma árvore bloqueia são arquivos separados, e esses eles precisam.", "Οι παίκτες δεν χρειάζονται τα ίδια δέντρα έρευνας. Τα αντικείμενα που κλειδώνει ένα δέντρο είναι ξεχωριστά αρχεία, και αυτά τα χρειάζονται.",
        "Spieler brauchen nicht dieselben Forschungsbäume. Die von einem Baum gesperrten Gegenstände sind eigene Dateien, und die brauchen sie.", "Les joueurs n'ont pas besoin des mêmes arbres de recherche. Les objets qu'un arbre verrouille sont des fichiers à part, et ceux-là sont nécessaires.", "Les joueurs n'ont pas besoin des mêmes arbres de recherche. Les objets qu'un arbre verrouille sont des fichiers à part, et ceux-là sont nécessaires.", "Gracze nie muszą mieć tych samych drzew badań. Przedmioty blokowane przez drzewo to osobne pliki i te muszą mieć.", "Гравцям не потрібні однакові дерева досліджень. Предмети, які блокує дерево, — окремі файли, і вони потрібні всім.";
    // A custom TSF's page.
    nozzle_card: "NOZZLE", "喷口", "噴口", "ノズル", "노즐",
        "TOBERA", "СОПЛО", "BOCAL", "ΑΚΡΟΦΥΣΙΟ",
        "DÜSE", "TUYÈRE", "TUYÈRE", "DYSZA", "СОПЛО";
    cockpit_card: "COCKPIT", "座舱", "座艙", "コックピット", "조종석",
        "CABINA", "КАБИНА", "CABINE", "ΠΙΛΟΤΗΡΙΟ",
        "COCKPIT", "COCKPIT", "COCKPIT", "KOKPIT", "КАБІНА";
    nozzle_unit: "Unit", "单元", "單元", "ユニット", "유닛",
        "Unidad", "Блок", "Unidade", "Μονάδα",
        "Einheit", "Unité", "Unité", "Zespół", "Блок";
    unit_right: "Right", "右", "右", "右", "오른쪽",
        "Derecha", "Правый", "Direita", "Δεξιά",
        "Rechts", "Droite", "Droite", "Prawy", "Правий";
    unit_left: "Left", "左", "左", "左", "왼쪽",
        "Izquierda", "Левый", "Esquerda", "Αριστερά",
        "Links", "Gauche", "Gauche", "Lewy", "Лівий";
    mirror_to_left: "Mirror to the left", "镜像到左侧", "鏡像到左側", "左にミラー", "왼쪽에 대칭 적용",
        "Reflejar a la izquierda", "Отразить на левый", "Espelhar à esquerda", "Κατοπτρισμός αριστερά",
        "Nach links spiegeln", "Copier en miroir à gauche", "Copier en miroir à gauche", "Odbij na lewo", "Віддзеркалити на лівий";
    mirror_to_right: "Mirror to the right", "镜像到右侧", "鏡像到右側", "右にミラー", "오른쪽에 대칭 적용",
        "Reflejar a la derecha", "Отразить на правый", "Espelhar à direita", "Κατοπτρισμός δεξιά",
        "Nach rechts spiegeln", "Copier en miroir à droite", "Copier en miroir à droite", "Odbij na prawo", "Віддзеркалити на правий";
    nozzle_mirror_help: "One set of numbers for both jump units.", "两个跳跃单元共用一组数值。", "兩個跳躍單元共用一組數值。", "左右のジャンプユニットで同じ数値を使います。", "양쪽 점프 유닛이 같은 값을 씁니다.",
        "Un solo juego de valores para ambas unidades de salto.", "Одни значения для обоих прыжковых блоков.", "Um só conjunto de números para as duas unidades de salto.", "Ένα σύνολο τιμών και για τις δύο μονάδες άλματος.",
        "Ein Wertesatz für beide Sprungeinheiten.", "Un seul jeu de valeurs pour les deux unités de saut.", "Un seul jeu de valeurs pour les deux unités de saut.", "Jeden zestaw liczb dla obu zespołów skokowych.", "Один набір чисел для обох стрибкових блоків.";
    nozzle_x: "Out", "向外", "向外", "外側", "바깥",
        "Fuera", "Наружу", "Fora", "Έξω",
        "Außen", "Écart", "Écart", "Na zewnątrz", "Назовні";
    nozzle_x_help: "Moves the flame away from the machine's middle.", "将尾焰移离机体中线。", "將尾焰移離機體中線。", "噴射炎を機体の中心から外側へ動かします。", "분사염을 기체 중심에서 바깥으로 옮깁니다.",
        "Aleja la llama del centro de la máquina.", "Отодвигает пламя от середины машины.", "Afasta a chama do meio da máquina.", "Απομακρύνει τη φλόγα από το κέντρο του μηχανήματος.",
        "Rückt die Flamme von der Mitte der Maschine weg.", "Éloigne la flamme du milieu de la machine.", "Éloigne la flamme du milieu de la machine.", "Odsuwa płomień od środka maszyny.", "Відсуває полум'я від середини машини.";
    nozzle_y: "Up", "向上", "向上", "上", "위",
        "Arriba", "Вверх", "Cima", "Πάνω",
        "Oben", "Haut", "Haut", "W górę", "Вгору";
    nozzle_y_help: "Moves the flame up.", "将尾焰上移。", "將尾焰上移。", "噴射炎を上へ動かします。", "분사염을 위로 옮깁니다.",
        "Sube la llama.", "Сдвигает пламя вверх.", "Move a chama para cima.", "Μετακινεί τη φλόγα προς τα πάνω.",
        "Schiebt die Flamme nach oben.", "Monte la flamme.", "Monte la flamme.", "Przesuwa płomień w górę.", "Зсуває полум'я вгору.";
    nozzle_z: "Back", "向后", "向後", "後ろ", "뒤",
        "Atrás", "Назад", "Trás", "Πίσω",
        "Hinten", "Arrière", "Arrière", "Do tyłu", "Назад";
    nozzle_z_help: "Moves the flame toward the machine's back.", "将尾焰向机体后方移动。", "將尾焰向機體後方移動。", "噴射炎を機体の後ろへ動かします。", "분사염을 기체 뒤쪽으로 옮깁니다.",
        "Mueve la llama hacia la espalda de la máquina.", "Сдвигает пламя к спине машины.", "Move a chama em direção às costas da máquina.", "Μετακινεί τη φλόγα προς την πλάτη του μηχανήματος.",
        "Schiebt die Flamme zum Rücken der Maschine.", "Déplace la flamme vers le dos de la machine.", "Déplace la flamme vers le dos de la machine.", "Przesuwa płomień w stronę pleców maszyny.", "Зсуває полум'я до спини машини.";
    nozzle_pitch: "Pitch", "俯仰", "俯仰", "ピッチ", "피치",
        "Cabeceo", "Тангаж", "Arfagem", "Κλίση",
        "Neigung", "Tangage", "Tangage", "Pochylenie", "Тангаж";
    nozzle_pitch_help: "Tips the flame up, or down with a negative number.", "使尾焰上抬，负数则下压。", "使尾焰上抬，負數則下壓。", "噴射炎を上に傾けます。負の値で下に傾きます。", "분사염을 위로 기울입니다. 음수는 아래로 기울입니다.",
        "Inclina la llama hacia arriba, o hacia abajo con un número negativo.", "Наклоняет пламя вверх, а с отрицательным числом — вниз.", "Inclina a chama para cima, ou para baixo com número negativo.", "Γέρνει τη φλόγα προς τα πάνω, ή προς τα κάτω με αρνητικό αριθμό.",
        "Kippt die Flamme nach oben, bei negativer Zahl nach unten.", "Incline la flamme vers le haut, ou vers le bas avec un nombre négatif.", "Incline la flamme vers le haut, ou vers le bas avec un nombre négatif.", "Przechyla płomień w górę, a z liczbą ujemną w dół.", "Нахиляє полум'я вгору, а з від'ємним числом — униз.";
    nozzle_yaw: "Outward", "外偏", "外偏", "外向き", "바깥 방향",
        "Hacia fuera", "Наружу", "Para fora", "Προς τα έξω",
        "Nach außen", "Vers l'extérieur", "Vers l'extérieur", "Na zewnątrz", "Назовні";
    nozzle_yaw_help: "Tips the flame outward, or inward with a negative number.", "使尾焰向外偏，负数则向内。", "使尾焰向外偏，負數則向內。", "噴射炎を外へ向けます。負の値で内へ向きます。", "분사염을 바깥으로 기울입니다. 음수는 안쪽입니다.",
        "Inclina la llama hacia fuera, o hacia dentro con un número negativo.", "Наклоняет пламя наружу, а с отрицательным числом — внутрь.", "Inclina a chama para fora, ou para dentro com número negativo.", "Γέρνει τη φλόγα προς τα έξω, ή προς τα μέσα με αρνητικό αριθμό.",
        "Kippt die Flamme nach außen, bei negativer Zahl nach innen.", "Incline la flamme vers l'extérieur, ou vers l'intérieur avec un nombre négatif.", "Incline la flamme vers l'extérieur, ou vers l'intérieur avec un nombre négatif.", "Przechyla płomień na zewnątrz, a z liczbą ujemną do środka.", "Нахиляє полум'я назовні, а з від'ємним числом — усередину.";
    nozzle_size: "Size", "大小", "大小", "大きさ", "크기",
        "Tamaño", "Размер", "Tamanho", "Μέγεθος",
        "Größe", "Taille", "Taille", "Rozmiar", "Розмір";
    nozzle_size_help: "The flame's width and length, as a multiple.", "尾焰宽度和长度的倍数。", "尾焰寬度和長度的倍數。", "噴射炎の幅と長さの倍率です。", "분사염의 너비와 길이 배율입니다.",
        "El ancho y el largo de la llama, como múltiplo.", "Ширина и длина пламени, множитель.", "A largura e o comprimento da chama, como múltiplo.", "Το πλάτος και το μήκος της φλόγας, ως πολλαπλάσιο.",
        "Breite und Länge der Flamme als Vielfaches.", "La largeur et la longueur de la flamme, en multiple.", "La largeur et la longueur de la flamme, en multiple.", "Szerokość i długość płomienia jako mnożnik.", "Ширина й довжина полум'я, множник.";
    nozzle_roll: "Roll", "翻滚", "翻滾", "ロール", "롤",
        "Alabeo", "Крен", "Rolagem", "Περιστροφή",
        "Rollen", "Roulis", "Roulis", "Przechył", "Крен";
    nozzle_roll_help: "Spins the flame about its length, its outer edge up.", "绕尾焰长轴旋转，使外缘上抬。", "繞尾焰長軸旋轉，使外緣上抬。", "噴射炎を長さの軸で回し、外側の縁を上げます。", "분사염을 길이 축으로 돌려 바깥 가장자리를 올립니다.",
        "Gira la llama sobre su longitud, con el borde exterior hacia arriba.", "Поворачивает пламя вокруг продольной оси, внешним краем вверх.", "Gira a chama em torno do comprimento, com a borda externa para cima.", "Περιστρέφει τη φλόγα γύρω από το μήκος της, με την εξωτερική άκρη προς τα πάνω.",
        "Dreht die Flamme um ihre Längsachse, Außenkante nach oben.", "Fait tourner la flamme sur sa longueur, bord extérieur vers le haut.", "Fait tourner la flamme sur sa longueur, bord extérieur vers le haut.", "Obraca płomień wokół jego długości, zewnętrzną krawędzią w górę.", "Обертає полум'я навколо поздовжньої осі, зовнішнім краєм угору.";
    nozzle_width: "Width", "宽度", "寬度", "幅", "너비",
        "Ancho", "Ширина", "Largura", "Πλάτος",
        "Breite", "Largeur", "Largeur", "Szerokość", "Ширина";
    nozzle_width_help: "The flame across the unit, as a multiple of the base machine's.", "尾焰横向尺寸，为基础机体的倍数。", "尾焰橫向尺寸，為基礎機體的倍數。", "ユニットを横切る向きの噴射炎。ベース機体の倍率です。", "유닛 가로 방향의 분사염, 기반 기체 대비 배율입니다.",
        "La llama de lado a lado de la unidad, como múltiplo de la de la máquina base.", "Пламя поперёк блока, множитель от базовой машины.", "A chama de lado a lado da unidade, como múltiplo da máquina base.", "Η φλόγα εγκάρσια στη μονάδα, ως πολλαπλάσιο της βασικής μηχανής.",
        "Die Flamme quer zur Einheit, als Vielfaches der Basismaschine.", "La flamme en travers de l'unité, en multiple de celle de la machine de base.", "La flamme en travers de l'unité, en multiple de celle de la machine de base.", "Płomień w poprzek zespołu, jako mnożnik maszyny bazowej.", "Полум'я поперек блока, множник від базової машини.";
    nozzle_thickness: "Thickness", "厚度", "厚度", "厚み", "두께",
        "Grosor", "Толщина", "Espessura", "Πάχος",
        "Dicke", "Épaisseur", "Épaisseur", "Grubość", "Товщина";
    nozzle_thickness_help: "The flame through the unit, as a multiple of the base machine's.", "尾焰厚度方向尺寸，为基础机体的倍数。", "尾焰厚度方向尺寸，為基礎機體的倍數。", "ユニットの厚み方向の噴射炎。ベース機体の倍率です。", "유닛 두께 방향의 분사염, 기반 기체 대비 배율입니다.",
        "La llama a través de la unidad, como múltiplo de la de la máquina base.", "Пламя сквозь блок, множитель от базовой машины.", "A chama através da unidade, como múltiplo da máquina base.", "Η φλόγα κατά βάθος της μονάδας, ως πολλαπλάσιο της βασικής μηχανής.",
        "Die Flamme durch die Einheit, als Vielfaches der Basismaschine.", "La flamme à travers l'unité, en multiple de celle de la machine de base.", "La flamme à travers l'unité, en multiple de celle de la machine de base.", "Płomień na wskroś zespołu, jako mnożnik maszyny bazowej.", "Полум'я крізь блок, множник від базової машини.";
    nozzle_flame: "Flame", "尾焰", "尾焰", "噴射炎", "분사염",
        "Llama", "Пламя", "Chama", "Φλόγα",
        "Flamme", "Flamme", "Flamme", "Płomień", "Полум'я";
    nozzle_no_model: "The model couldn't be loaded, so type the numbers.", "无法加载模型，请直接输入数值。", "無法載入模型，請直接輸入數值。", "モデルを読み込めないため、数値を入力してください。", "모델을 불러올 수 없으니 값을 직접 입력하세요.",
        "No se pudo cargar el modelo, así que escribe los números.", "Модель не удалось загрузить, введите числа вручную.", "Não foi possível carregar o modelo, então digite os números.", "Το μοντέλο δεν φορτώθηκε, οπότε πληκτρολογήστε τις τιμές.",
        "Das Modell konnte nicht geladen werden, gib die Zahlen ein.", "Impossible de charger le modèle, saisissez les valeurs.", "Impossible de charger le modèle, saisissez les valeurs.", "Nie udało się wczytać modelu, więc wpisz liczby.", "Модель не вдалося завантажити, введіть числа вручну.";
    nozzle_adjust_help: "Open the machine's model and drag the colored arrows to place the flame.", "打开机体模型，拖动彩色箭头放置尾焰。", "開啟機體模型，拖曳彩色箭頭放置尾焰。", "機体のモデルを開き、色付きの矢印をドラッグして噴射炎を置きます。", "기체 모델을 열고 색깔 있는 화살표를 끌어 분사염을 배치합니다.",
        "Abre el modelo de la máquina y arrastra las flechas de colores para colocar la llama.", "Откройте модель машины и тяните цветные стрелки, чтобы разместить пламя.", "Abra o modelo da máquina e arraste as setas coloridas para posicionar a chama.", "Ανοίξτε το μοντέλο του μηχανήματος και σύρετε τα χρωματιστά βέλη για να τοποθετήσετε τη φλόγα.",
        "Öffne das Maschinenmodell und ziehe die farbigen Pfeile, um die Flamme zu platzieren.", "Ouvrez le modèle de la machine et faites glisser les flèches colorées pour placer la flamme.", "Ouvrez le modèle de la machine et faites glisser les flèches colorées pour placer la flamme.", "Otwórz model maszyny i przeciągaj kolorowe strzałki, aby ustawić płomień.", "Відкрийте модель машини й тягніть кольорові стрілки, щоб розмістити полум'я.";
    system_voice: "System voice", "系统语音", "系統語音", "システム音声", "시스템 음성",
        "Voz del sistema", "Голос системы", "Voz do sistema", "Φωνή συστήματος",
        "Systemstimme", "Voix du système", "Voix du système", "Głos systemu", "Голос системи";
    system_voice_help: "The language of the machine's system voice. A player who picks another cockpit voice in the settings hears that one.", "机体系统语音的语言。若玩家在设置中选择了其他座舱语音，则播放其选择的语音。", "機體系統語音的語言。若玩家在設定中選擇了其他座艙語音，則播放其選擇的語音。", "機体のシステム音声の言語です。設定で別のコックピット音声を選んだプレイヤーには、その音声が流れます。", "기체 시스템 음성의 언어입니다. 설정에서 다른 조종석 음성을 고른 플레이어에게는 그 음성이 들립니다.",
        "El idioma de la voz del sistema de la máquina. Un jugador que elija otra voz de cabina en los ajustes oirá esa.", "Язык голоса бортовой системы. Игрок, выбравший в настройках другой голос кабины, услышит его.", "O idioma da voz do sistema da máquina. Quem escolher outra voz de cabine nas configurações ouvirá essa.", "Η γλώσσα της φωνής συστήματος του μηχανήματος. Ένας παίκτης που διαλέγει άλλη φωνή πιλοτηρίου στις ρυθμίσεις ακούει εκείνη.",
        "Die Sprache der Systemstimme der Maschine. Wer in den Einstellungen eine andere Cockpitstimme wählt, hört diese.", "La langue de la voix système de la machine. Un joueur qui choisit une autre voix de cockpit dans les réglages entend celle-là.", "La langue de la voix système de la machine. Un joueur qui choisit une autre voix de cockpit dans les réglages entend celle-là.", "Język głosu systemu maszyny. Gracz, który wybierze w ustawieniach inny głos kokpitu, usłyszy tamten.", "Мова голосу бортової системи. Гравець, який вибрав у налаштуваннях інший голос кабіни, чутиме його.";
    voice_japanese: "Japanese", "日语", "日語", "日本語", "일본어",
        "Japonés", "Японский", "Japonês", "Ιαπωνικά",
        "Japanisch", "Japonais", "Japonais", "Japoński", "Японська";
    voice_american: "American English", "美式英语", "美式英語", "アメリカ英語", "미국 영어",
        "Inglés estadounidense", "Американский английский", "Inglês americano", "Αμερικανικά αγγλικά",
        "Amerikanisches Englisch", "Anglais américain", "Anglais américain", "Angielski (USA)", "Американська англійська";
    voice_russian: "Russian", "俄语", "俄語", "ロシア語", "러시아어",
        "Ruso", "Русский", "Russo", "Ρωσικά",
        "Russisch", "Russe", "Russe", "Rosyjski", "Російська";
    voice_german: "German", "德语", "德語", "ドイツ語", "독일어",
        "Alemán", "Немецкий", "Alemão", "Γερμανικά",
        "Deutsch", "Allemand", "Allemand", "Niemiecki", "Німецька";
    voice_chinese: "Chinese", "中文", "中文", "中国語", "중국어",
        "Chino", "Китайский", "Chinês", "Κινεζικά",
        "Chinesisch", "Chinois", "Chinois", "Chiński", "Китайська";
    cockpit_block: "Cockpit block", "座舱模块", "座艙模組", "コックピットブロック", "조종석 블록",
        "Bloque de cabina", "Блок кабины", "Bloco da cabine", "Μπλοκ πιλοτηρίου",
        "Cockpitblock", "Bloc cockpit", "Bloc cockpit", "Blok kokpitu", "Блок кабіни";
    cockpit_block_help: "The base machine's cockpit block, which is drawn over the model. The view from the cockpit does not change.", "基础机体的座舱模块，会叠加显示在模型上。座舱内视角不变。", "基礎機體的座艙模組，會疊加顯示在模型上。座艙內視角不變。", "ベース機体のコックピットブロックは、モデルに重ねて描かれます。コックピット視点は変わりません。", "기반 기체의 조종석 블록은 모델 위에 그려집니다. 조종석 시점은 바뀌지 않습니다.",
        "El bloque de cabina de la máquina base, que se dibuja sobre el modelo. La vista desde la cabina no cambia.", "Блок кабины базовой машины, рисуется поверх модели. Вид из кабины не меняется.", "O bloco da cabine da máquina base, desenhado sobre o modelo. A vista da cabine não muda.", "Το μπλοκ πιλοτηρίου της βασικής μηχανής, που σχεδιάζεται πάνω από το μοντέλο. Η θέα από το πιλοτήριο δεν αλλάζει.",
        "Der Cockpitblock der Basismaschine, der über dem Modell gezeichnet wird. Die Sicht aus dem Cockpit bleibt gleich.", "Le bloc cockpit de la machine de base, dessiné par-dessus le modèle. La vue depuis le cockpit ne change pas.", "Le bloc cockpit de la machine de base, dessiné par-dessus le modèle. La vue depuis le cockpit ne change pas.", "Blok kokpitu maszyny bazowej, rysowany na modelu. Widok z kokpitu się nie zmienia.", "Блок кабіни базової машини, що малюється поверх моделі. Вигляд із кабіни не змінюється.";
    cockpit_hide: "Hide it from outside", "从外部隐藏", "從外部隱藏", "外から隠す", "밖에서 숨기기",
        "Ocultarlo por fuera", "Скрыть снаружи", "Ocultar por fora", "Απόκρυψη απ' έξω",
        "Von außen ausblenden", "Masquer de l'extérieur", "Masquer de l'extérieur", "Ukryj z zewnątrz", "Приховати ззовні";
    cockpit_move: "Move x, y, z", "移动 x, y, z", "移動 x, y, z", "移動 x, y, z", "이동 x, y, z",
        "Mover x, y, z", "Сдвиг x, y, z", "Mover x, y, z", "Μετακίνηση x, y, z",
        "Verschieben x, y, z", "Déplacer x, y, z", "Déplacer x, y, z", "Przesunięcie x, y, z", "Зсув x, y, z";
    cockpit_move_help: "Moves the cockpit block, in metres: x out, y up, z back.", "移动座舱模块，单位为米：x 向外，y 向上，z 向后。", "移動座艙模組，單位為公尺：x 向外，y 向上，z 向後。", "コックピットブロックをメートル単位で動かします：x は外側、y は上、z は後ろ。", "조종석 블록을 미터 단위로 옮깁니다: x 바깥, y 위, z 뒤.",
        "Mueve el bloque de cabina, en metros: x hacia fuera, y arriba, z atrás.", "Сдвигает блок кабины, в метрах: x наружу, y вверх, z назад.", "Move o bloco da cabine, em metros: x para fora, y para cima, z para trás.", "Μετακινεί το μπλοκ πιλοτηρίου, σε μέτρα: x έξω, y πάνω, z πίσω.",
        "Verschiebt den Cockpitblock in Metern: x nach außen, y nach oben, z nach hinten.", "Déplace le bloc cockpit, en mètres : x vers l'extérieur, y vers le haut, z vers l'arrière.", "Déplace le bloc cockpit, en mètres : x vers l'extérieur, y vers le haut, z vers l'arrière.", "Przesuwa blok kokpitu, w metrach: x na zewnątrz, y w górę, z do tyłu.", "Зсуває блок кабіни, у метрах: x назовні, y вгору, z назад.";
    custom_tsf_footer: "Joints and the model are set in the game's TSF BUILDER. Saving rewrites tsf.json and keeps what this page doesn't show.", "关节和模型在游戏的 TSF BUILDER 中设置。保存会重写 tsf.json，并保留本页未显示的内容。", "關節和模型在遊戲的 TSF BUILDER 中設定。儲存會重寫 tsf.json，並保留本頁未顯示的內容。", "関節とモデルはゲームの TSF BUILDER で設定します。保存すると tsf.json を書き直し、このページにない内容は残します。", "관절과 모델은 게임의 TSF BUILDER에서 설정합니다. 저장하면 tsf.json을 다시 쓰며, 이 페이지에 없는 내용은 유지합니다.",
        "Las articulaciones y el modelo se ajustan en el TSF BUILDER del juego. Al guardar se reescribe tsf.json y se conserva lo que esta página no muestra.", "Суставы и модель настраиваются в TSF BUILDER игры. Сохранение перезаписывает tsf.json и оставляет то, что эта страница не показывает.", "As juntas e o modelo são definidos no TSF BUILDER do jogo. Salvar reescreve o tsf.json e mantém o que esta página não mostra.", "Οι αρθρώσεις και το μοντέλο ρυθμίζονται στο TSF BUILDER του παιχνιδιού. Η αποθήκευση ξαναγράφει το tsf.json και διατηρεί όσα δεν δείχνει αυτή η σελίδα.",
        "Gelenke und Modell werden im TSF BUILDER des Spiels eingestellt. Speichern schreibt tsf.json neu und behält, was diese Seite nicht zeigt.", "Les articulations et le modèle se règlent dans le TSF BUILDER du jeu. Enregistrer réécrit tsf.json et conserve ce que cette page ne montre pas.", "Les articulations et le modèle se règlent dans le TSF BUILDER du jeu. Enregistrer réécrit tsf.json et conserve ce que cette page ne montre pas.", "Przeguby i model ustawia się w TSF BUILDER w grze. Zapis przepisuje tsf.json i zachowuje to, czego ta strona nie pokazuje.", "Суглоби та модель налаштовуються в TSF BUILDER гри. Збереження перезаписує tsf.json і лишає те, чого ця сторінка не показує.";

    // The switch above each list.
    show_all: "All", "全部", "全部", "すべて", "전체",
        "Todos", "Все", "Todos", "Όλα",
        "Alle", "Tous", "Tous", "Wszystkie", "Усі";
    show_enabled: "Enabled", "已启用", "已啟用", "有効", "활성화됨",
        "Activados", "Включённые", "Ativados", "Ενεργά",
        "Aktiviert", "Activés", "Activés", "Włączone", "Увімкнені";
    show_disabled: "Disabled", "已停用", "已停用", "無効", "비활성화됨",
        "Desactivados", "Отключённые", "Desativados", "Ανενεργά",
        "Deaktiviert", "Désactivés", "Désactivés", "Wyłączone", "Вимкнені";
    // The top bar, the settings and the status bar.
    version_unknown: "version unknown", "版本未知", "版本未知", "バージョン不明", "버전 알 수 없음",
        "versión desconocida", "версия неизвестна", "versão desconhecida", "άγνωστη έκδοση",
        "Version unbekannt", "version inconnue", "version inconnue", "nieznana wersja", "версія невідома";
    unknown: "unknown", "未知", "未知", "不明", "알 수 없음",
        "desconocido", "неизвестно", "desconhecido", "άγνωστο",
        "unbekannt", "inconnu", "inconnu", "nieznane", "невідомо";
    game_folder_not_found: "Game folder not found", "未找到游戏文件夹", "找不到遊戲資料夾", "ゲームフォルダーが見つかりません", "게임 폴더를 찾을 수 없음",
        "No se encontró la carpeta del juego", "Папка игры не найдена", "Pasta do jogo não encontrada", "Ο φάκελος του παιχνιδιού δεν βρέθηκε",
        "Spielordner nicht gefunden", "Dossier du jeu introuvable", "Dossier du jeu introuvable", "Nie znaleziono folderu gry", "Теку гри не знайдено";
    choose: "Choose…", "选择…", "選擇…", "選択…", "선택…",
        "Elegir…", "Выбрать…", "Escolher…", "Επιλογή…",
        "Wählen…", "Choisir…", "Choisir…", "Wybierz…", "Вибрати…";
    agent_access: "Allow coding agents (ndivmm-cli)", "允许编程代理（ndivmm-cli）", "允許程式代理（ndivmm-cli）", "コーディングエージェントを許可（ndivmm-cli）", "코딩 에이전트 허용 (ndivmm-cli)",
        "Permitir agentes de código (ndivmm-cli)", "Разрешить агентам-программистам (ndivmm-cli)", "Permitir agentes de código (ndivmm-cli)", "Να επιτρέπονται πράκτορες κώδικα (ndivmm-cli)",
        "Coding-Agenten erlauben (ndivmm-cli)", "Autoriser les agents de code (ndivmm-cli)", "Autoriser les agents de code (ndivmm-cli)", "Zezwól agentom programistycznym (ndivmm-cli)", "Дозволити агентам-програмістам (ndivmm-cli)";
    agent_access_note: "Most players can ignore this. To use ndivmm-cli, build it from source (see the README), then tick the box above. It is not included in the download.", "大多数玩家无需理会。如需使用 ndivmm-cli，请从源代码构建（见 README），然后勾选上方的复选框。下载包中不包含它。", "大多數玩家無需理會。如需使用 ndivmm-cli，請從原始碼建置（見 README），然後勾選上方的核取方塊。下載檔中不包含它。", "ほとんどのプレイヤーは気にする必要はありません。ndivmm-cli を使うには、ソースからビルドし（README を参照）、上のチェックボックスをオンにしてください。ダウンロードには含まれていません。", "대부분의 플레이어는 신경 쓰지 않아도 됩니다. ndivmm-cli를 사용하려면 소스에서 빌드한 다음(README 참조) 위의 상자를 선택하세요. 다운로드에는 포함되어 있지 않습니다.",
        "La mayoría de los jugadores puede ignorar esto. Para usar ndivmm-cli, compílalo desde el código fuente (consulta el README) y marca la casilla de arriba. No viene incluido en la descarga.", "Большинству игроков это не нужно. Чтобы использовать ndivmm-cli, соберите его из исходного кода (см. README) и установите флажок выше. В загружаемый файл он не входит.", "A maioria dos jogadores pode ignorar isto. Para usar o ndivmm-cli, compile-o a partir do código-fonte (veja o README) e marque a caixa acima. Ele não vem no download.", "Οι περισσότεροι παίκτες μπορούν να το αγνοήσουν. Για να χρησιμοποιήσετε το ndivmm-cli, μεταγλωττίστε το από τον πηγαίο κώδικα (δείτε το README) και επιλέξτε το παραπάνω πλαίσιο. Δεν περιλαμβάνεται στη λήψη.",
        "Die meisten Spieler können das ignorieren. Um ndivmm-cli zu nutzen, erstelle es aus dem Quellcode (siehe README) und setze dann den Haken oben. Es ist nicht im Download enthalten.", "La plupart des joueurs peuvent ignorer ceci. Pour utiliser ndivmm-cli, compilez-le à partir du code source (voir le README), puis cochez la case ci-dessus. Il n'est pas inclus dans le téléchargement.", "La plupart des joueurs peuvent ignorer ceci. Pour utiliser ndivmm-cli, compilez-le à partir du code source (voir le README), puis cochez la case ci-dessus. Il n'est pas inclus dans le téléchargement.", "Większość graczy może to pominąć. Aby korzystać z ndivmm-cli, zbuduj go ze źródeł (zobacz README), a potem zaznacz pole powyżej. Nie jest dołączony do pobieranego pliku.", "Більшості гравців це не потрібно. Щоб користуватися ndivmm-cli, зберіть його з вихідного коду (див. README) і встановіть прапорець вище. У завантажуваний файл він не входить.";
    agent_access_warning: "Programs that run ndivmm-cli can then change and delete your mods, pilots and user files, and start the game. This does not limit a program that can already change files on this computer.", "开启后，运行 ndivmm-cli 的程序可以修改和删除你的模组、驾驶员和用户文件，并启动游戏。它无法限制本来就能在这台电脑上修改文件的程序。", "開啟後，執行 ndivmm-cli 的程式可以修改和刪除你的模組、駕駛員與使用者檔案，並啟動遊戲。它無法限制原本就能在這台電腦上修改檔案的程式。", "有効にすると、ndivmm-cli を実行するプログラムは MOD・パイロット・ユーザーファイルを変更・削除し、ゲームを起動できます。このコンピューターのファイルをもともと変更できるプログラムは制限できません。", "켜면 ndivmm-cli를 실행하는 프로그램이 모드, 파일럿, 사용자 파일을 변경 및 삭제하고 게임을 실행할 수 있습니다. 이미 이 컴퓨터의 파일을 바꿀 수 있는 프로그램은 제한하지 못합니다.",
        "Los programas que ejecuten ndivmm-cli podrán cambiar y borrar tus mods, pilotos y archivos de usuario, e iniciar el juego. Esto no limita a un programa que ya pueda cambiar archivos en este equipo.", "Программы, запускающие ndivmm-cli, смогут изменять и удалять ваши моды, пилотов и пользовательские файлы и запускать игру. Это не ограничивает программу, которая и так может менять файлы на этом компьютере.", "Programas que executam o ndivmm-cli poderão alterar e excluir seus mods, pilotos e arquivos do usuário, e iniciar o jogo. Isso não limita um programa que já pode alterar arquivos neste computador.", "Τα προγράμματα που εκτελούν το ndivmm-cli θα μπορούν να αλλάζουν και να διαγράφουν τα mod, τους πιλότους και τα αρχεία χρήστη και να ξεκινούν το παιχνίδι. Αυτό δεν περιορίζει ένα πρόγραμμα που μπορεί ήδη να αλλάζει αρχεία σε αυτόν τον υπολογιστή.",
        "Programme, die ndivmm-cli ausführen, können dann deine Mods, Piloten und Benutzerdateien ändern und löschen und das Spiel starten. Ein Programm, das ohnehin Dateien auf diesem Computer ändern kann, wird dadurch nicht eingeschränkt.", "Les programmes qui exécutent ndivmm-cli pourront alors modifier et supprimer vos mods, pilotes et fichiers utilisateur, et lancer le jeu. Cela ne limite pas un programme qui peut déjà modifier des fichiers sur cet ordinateur.", "Les programmes qui exécutent ndivmm-cli pourront alors modifier et supprimer vos mods, pilotes et fichiers utilisateur, et lancer le jeu. Cela ne limite pas un programme qui peut déjà modifier des fichiers sur cet ordinateur.", "Programy uruchamiające ndivmm-cli będą mogły zmieniać i usuwać twoje mody, pilotów i pliki użytkownika oraz uruchamiać grę. Nie ogranicza to programu, który i tak może zmieniać pliki na tym komputerze.", "Програми, що запускають ndivmm-cli, зможуть змінювати й видаляти ваші моди, пілотів і файли користувача та запускати гру. Це не обмежує програму, яка й так може змінювати файли на цьому комп'ютері.";
    telemetry_q: "Help improve the manager?", "愿意帮助改进管理器吗？", "願意協助改進管理器嗎？", "マネージャーの改善に協力しますか？", "매니저 개선을 도와주시겠어요?",
        "¿Ayudas a mejorar el gestor?", "Помочь улучшить менеджер?", "Quer ajudar a melhorar o gerenciador?", "Θέλετε να βοηθήσετε στη βελτίωση του διαχειριστή;",
        "Möchtest du helfen, den Manager zu verbessern?", "Aider à améliorer le gestionnaire ?", "Aider à améliorer le gestionnaire?", "Pomożesz ulepszyć menedżera?", "Допомогти покращити менеджер?";
    telemetry_sent: "If you agree, the manager sends crash reports and usage statistics to its developer through Sentry, an online service. They say which features you use, how many mods, pilots and user files you have, the versions of the manager, the game and Windows, and your language, with a random ID for this copy of the manager.", "如果你同意，管理器会通过在线服务 Sentry 向开发者发送崩溃报告和使用统计。内容包括你使用的功能，模组、驾驶员和用户文件的数量，管理器、游戏和 Windows 的版本，以及你的语言，并附带此管理器副本的随机 ID。", "如果你同意，管理器會透過線上服務 Sentry 向開發者傳送當機報告和使用統計。內容包括你使用的功能，模組、駕駛員與使用者檔案的數量，管理器、遊戲和 Windows 的版本，以及你的語言，並附上此管理器副本的隨機 ID。", "同意すると、マネージャーはオンラインサービス Sentry を通じて、クラッシュレポートと使用統計を開発者に送信します。内容は、使った機能、MOD・パイロット・ユーザーファイルの数、マネージャー・ゲーム・Windows のバージョン、言語、そしてこのマネージャーに割り当てたランダムな ID です。", "동의하면 매니저가 온라인 서비스 Sentry를 통해 충돌 보고서와 사용 통계를 개발자에게 보냅니다. 사용한 기능, 모드·파일럿·사용자 파일의 수, 매니저·게임·Windows의 버전, 언어, 그리고 이 매니저에 부여된 무작위 ID가 포함됩니다.",
        "Si aceptas, el gestor envía informes de fallos y estadísticas de uso a su desarrollador a través de Sentry, un servicio en línea. Indican qué funciones usas, cuántos mods, pilotos y archivos de usuario tienes, las versiones del gestor, del juego y de Windows, y tu idioma, con un ID aleatorio para esta copia del gestor.", "Если вы согласитесь, менеджер будет отправлять разработчику отчёты о сбоях и статистику использования через онлайн-сервис Sentry. В них указано, какими функциями вы пользуетесь, сколько у вас модов, пилотов и пользовательских файлов, версии менеджера, игры и Windows и ваш язык, а также случайный ID этой копии менеджера.", "Se você concordar, o gerenciador envia relatórios de falhas e estatísticas de uso ao desenvolvedor por meio do Sentry, um serviço on-line. Eles informam quais recursos você usa, quantos mods, pilotos e arquivos do usuário você tem, as versões do gerenciador, do jogo e do Windows e o seu idioma, com um ID aleatório para esta cópia do gerenciador.", "Αν συμφωνήσετε, ο διαχειριστής στέλνει αναφορές σφαλμάτων και στατιστικά χρήσης στον προγραμματιστή του μέσω του Sentry, μιας διαδικτυακής υπηρεσίας. Αναφέρουν ποιες λειτουργίες χρησιμοποιείτε, πόσα mod, πιλότους και αρχεία χρήστη έχετε, τις εκδόσεις του διαχειριστή, του παιχνιδιού και των Windows και τη γλώσσα σας, με ένα τυχαίο ID για αυτό το αντίγραφο του διαχειριστή.",
        "Wenn du zustimmst, sendet der Manager Absturzberichte und Nutzungsstatistiken über den Onlinedienst Sentry an seinen Entwickler. Sie enthalten, welche Funktionen du nutzt, wie viele Mods, Piloten und Benutzerdateien du hast, die Versionen von Manager, Spiel und Windows und deine Sprache, dazu eine zufällige ID für diese Kopie des Managers.", "Si vous acceptez, le gestionnaire envoie des rapports de plantage et des statistiques d'utilisation à son développeur via Sentry, un service en ligne. Ils indiquent les fonctions que vous utilisez, le nombre de vos mods, pilotes et fichiers utilisateur, les versions du gestionnaire, du jeu et de Windows, et votre langue, avec un ID aléatoire pour cette copie du gestionnaire.", "Si vous acceptez, le gestionnaire envoie des rapports de plantage et des statistiques d'utilisation à son développeur par l'entremise de Sentry, un service en ligne. Ils indiquent les fonctions que vous utilisez, le nombre de vos mods, pilotes et fichiers utilisateur, les versions du gestionnaire, du jeu et de Windows, et votre langue, avec un ID aléatoire pour cette copie du gestionnaire.", "Jeśli się zgodzisz, menedżer będzie wysyłać swojemu twórcy raporty o awariach i statystyki użycia przez usługę internetową Sentry. Zawierają one informacje o tym, z jakich funkcji korzystasz, ile masz modów, pilotów i plików użytkownika, wersje menedżera, gry i systemu Windows oraz twój język, a także losowy identyfikator tej kopii menedżera.", "Якщо ви погодитеся, менеджер надсилатиме розробнику звіти про збої та статистику використання через онлайн-сервіс Sentry. У них зазначено, якими функціями ви користуєтеся, скільки у вас модів, пілотів і файлів користувача, версії менеджера, гри та Windows і вашу мову, а також випадковий ID цієї копії менеджера.";
    telemetry_never: "Never sent: the names of your mods, pilots, profiles or files, folder paths, anything you type, or the name of your PC.", "绝不发送：模组、驾驶员、配置或文件的名称，文件夹路径，你输入的任何内容，以及你的电脑名称。", "絕不傳送：模組、駕駛員、設定檔或檔案的名稱，資料夾路徑，你輸入的任何內容，以及你的電腦名稱。", "送信しないもの：MOD・パイロット・プロファイル・ファイルの名前、フォルダーのパス、入力した内容、PC の名前。", "절대 보내지 않는 것: 모드·파일럿·프로필·파일의 이름, 폴더 경로, 입력한 내용, PC 이름.",
        "Nunca se envía: los nombres de tus mods, pilotos, perfiles o archivos, rutas de carpetas, nada de lo que escribas ni el nombre de tu PC.", "Никогда не отправляется: названия ваших модов, пилотов, профилей и файлов, пути к папкам, введённый вами текст и имя вашего ПК.", "Nunca são enviados: os nomes dos seus mods, pilotos, perfis ou arquivos, caminhos de pastas, nada do que você digita nem o nome do seu PC.", "Δεν στέλνονται ποτέ: τα ονόματα των mod, των πιλότων, των προφίλ ή των αρχείων σας, διαδρομές φακέλων, οτιδήποτε πληκτρολογείτε ή το όνομα του υπολογιστή σας.",
        "Nie gesendet werden: die Namen deiner Mods, Piloten, Profile oder Dateien, Ordnerpfade, deine Eingaben und der Name deines PCs.", "Jamais envoyés : les noms de vos mods, pilotes, profils ou fichiers, les chemins de dossiers, ce que vous saisissez et le nom de votre PC.", "Jamais envoyés : les noms de vos mods, pilotes, profils ou fichiers, les chemins de dossiers, ce que vous saisissez et le nom de votre PC.", "Nigdy nie są wysyłane: nazwy twoich modów, pilotów, profili ani plików, ścieżki folderów, wpisywany tekst ani nazwa komputera.", "Ніколи не надсилається: назви ваших модів, пілотів, профілів і файлів, шляхи до тек, введений вами текст та ім'я вашого ПК.";
    telemetry_later: "You can change this in the settings at any time.", "你可以随时在设置中更改。", "你可以隨時在設定中變更。", "設定でいつでも変更できます。", "설정에서 언제든지 바꿀 수 있습니다.",
        "Puedes cambiarlo en los ajustes en cualquier momento.", "Это можно изменить в настройках в любое время.", "Você pode mudar isso nas configurações a qualquer momento.", "Μπορείτε να το αλλάξετε στις ρυθμίσεις οποιαδήποτε στιγμή.",
        "Du kannst das jederzeit in den Einstellungen ändern.", "Vous pouvez changer cela à tout moment dans les paramètres.", "Vous pouvez changer cela en tout temps dans les paramètres.", "Możesz to zmienić w ustawieniach w każdej chwili.", "Це можна змінити в налаштуваннях будь-коли.";
    telemetry_share: "Share", "同意发送", "同意傳送", "送信する", "보내기",
        "Compartir", "Отправлять", "Compartilhar", "Αποστολή",
        "Teilen", "Partager", "Partager", "Wysyłaj", "Надсилати";
    telemetry_decline: "No thanks", "不了，谢谢", "不用了，謝謝", "送信しない", "보내지 않기",
        "No, gracias", "Нет, спасибо", "Não, obrigado", "Όχι, ευχαριστώ",
        "Nein, danke", "Non merci", "Non merci", "Nie, dziękuję", "Ні, дякую";
    telemetry_setting: "Share crash reports and usage statistics", "发送崩溃报告和使用统计", "傳送當機報告和使用統計", "クラッシュレポートと使用統計を送信する", "충돌 보고서와 사용 통계 보내기",
        "Compartir informes de fallos y estadísticas de uso", "Отправлять отчёты о сбоях и статистику использования", "Compartilhar relatórios de falhas e estatísticas de uso", "Αποστολή αναφορών σφαλμάτων και στατιστικών χρήσης",
        "Absturzberichte und Nutzungsstatistiken teilen", "Partager les rapports de plantage et les statistiques d'utilisation", "Partager les rapports de plantage et les statistiques d'utilisation", "Wysyłaj raporty o awariach i statystyki użycia", "Надсилати звіти про збої та статистику використання";
    telemetry_policy: "Data collection policy", "数据收集政策", "資料收集政策", "データ収集ポリシー", "데이터 수집 정책",
        "Política de datos", "Политика сбора данных", "Política de dados", "Πολιτική δεδομένων",
        "Datenrichtlinie", "Politique de collecte", "Politique de collecte", "Zasady zbierania danych", "Політика збору даних";
    telemetry_id: "Random ID", "随机 ID", "隨機 ID", "ランダムな ID", "무작위 ID",
        "ID aleatorio", "Случайный ID", "ID aleatório", "Τυχαίο ID",
        "Zufällige ID", "ID aléatoire", "ID aléatoire", "Losowy identyfikator", "Випадковий ID";
    telemetry_id_copy: "Copy", "复制", "複製", "コピー", "복사",
        "Copiar", "Копировать", "Copiar", "Αντιγραφή",
        "Kopieren", "Copier", "Copier", "Kopiuj", "Копіювати";
    telemetry_id_copied: "Copied your random ID.", "已复制你的随机 ID。", "已複製你的隨機 ID。", "ランダムな ID をコピーしました。", "무작위 ID를 복사했습니다.",
        "Se copió tu ID aleatorio.", "Ваш случайный ID скопирован.", "Seu ID aleatório foi copiado.", "Το τυχαίο ID σας αντιγράφηκε.",
        "Deine zufällige ID wurde kopiert.", "Votre ID aléatoire a été copié.", "Votre ID aléatoire a été copié.", "Skopiowano twój losowy identyfikator.", "Ваш випадковий ID скопійовано.";
    telemetry_id_note: "Copy it before you turn sharing off. That deletes the ID, and a request for your data needs it.", "请在关闭发送之前复制它。关闭会删除此 ID，而索取你的数据时需要用到它。", "請在關閉傳送之前複製它。關閉會刪除此 ID，而索取你的資料時需要用到它。", "送信をオフにする前にコピーしてください。オフにすると ID は削除され、データを請求するときにはこの ID が必要です。", "보내기를 끄기 전에 복사해 두세요. 끄면 ID가 삭제되며, 데이터를 요청하려면 이 ID가 필요합니다.",
        "Cópialo antes de desactivar el envío. Al desactivarlo se borra el ID, y una solicitud de tus datos lo necesita.", "Скопируйте его, прежде чем отключать отправку. Отключение удаляет ID, а он нужен для запроса ваших данных.", "Copie-o antes de desativar o compartilhamento. Isso exclui o ID, e um pedido dos seus dados precisa dele.", "Αντιγράψτε το πριν απενεργοποιήσετε την αποστολή. Η απενεργοποίηση διαγράφει το ID, και ένα αίτημα για τα δεδομένα σας το χρειάζεται.",
        "Kopiere sie, bevor du das Teilen ausschaltest. Dabei wird die ID gelöscht, und eine Anfrage nach deinen Daten braucht sie.", "Copiez-le avant de désactiver le partage. Cela supprime l'ID, et une demande concernant vos données en a besoin.", "Copiez-le avant de désactiver le partage. Cela supprime l'ID, et une demande concernant vos données en a besoin.", "Skopiuj go, zanim wyłączysz wysyłanie. Wyłączenie usuwa identyfikator, a jest on potrzebny, gdy poprosisz o swoje dane.", "Скопіюйте його, перш ніж вимикати надсилання. Вимкнення видаляє ID, а він потрібен для запиту ваших даних.";
    manager_busy: "The manager is busy with another change. Try again.", "管理器正在处理另一项更改，请重试。", "管理器正在處理另一項變更，請再試一次。", "マネージャーは別の変更を処理中です。もう一度お試しください。", "매니저가 다른 변경을 처리 중입니다. 다시 시도하세요.",
        "El gestor está ocupado con otro cambio. Inténtalo de nuevo.", "Менеджер занят другим изменением. Повторите попытку.", "O gerenciador está ocupado com outra alteração. Tente novamente.", "Ο διαχειριστής είναι απασχολημένος με άλλη αλλαγή. Δοκιμάστε ξανά.",
        "Der Manager ist mit einer anderen Änderung beschäftigt. Versuche es erneut.", "Le gestionnaire est occupé par une autre modification. Réessayez.", "Le gestionnaire est occupé par une autre modification. Réessayez.", "Menedżer jest zajęty inną zmianą. Spróbuj ponownie.", "Менеджер зайнятий іншою зміною. Спробуйте ще раз.";
    tab_editor: "Mod Editor", "模组编辑器", "模組編輯器", "MODエディター", "모드 편집기",
        "Editor de mods", "Редактор модов", "Editor de mods", "Επεξεργαστής mod",
        "Mod-Editor", "Éditeur de mods", "Éditeur de mods", "Edytor modów", "Редактор модів";
    enable_mod_editor_q: "Enable Mod Editor?", "启用模组编辑器？", "啟用模組編輯器？", "MODエディターを有効にしますか？", "모드 편집기를 활성화할까요?",
        "¿Activar el Editor de mods?", "Включить редактор модов?", "Ativar o Editor de mods?", "Ενεργοποίηση του Επεξεργαστή mod;",
        "Mod-Editor aktivieren?", "Activer l'éditeur de mods ?", "Activer l'éditeur de mods?", "Włączyć Edytor modów?", "Увімкнути редактор модів?";
    enable_mod_editor_warning: "Game balance is your responsibility. Do not expect support from a mod's original author for a mod you have edited.", "游戏平衡由您自行负责。请不要指望模组原作者为您编辑过的模组提供支持。", "遊戲平衡由您自行負責。請不要期待模組原作者為您編輯過的模組提供支援。", "ゲームバランスは自己責任です。編集したMODについて、元の作者のサポートは期待しないでください。", "게임 밸런스는 사용자 책임입니다. 편집한 모드에 대해 원작자의 지원을 기대하지 마세요.",
        "El equilibrio del juego es responsabilidad tuya. No esperes que el autor original de un mod te dé soporte para un mod que hayas editado.", "Ответственность за игровой баланс лежит на вас. Не рассчитывайте на поддержку автора мода, если вы его изменили.", "O equilíbrio do jogo é responsabilidade sua. Não espere suporte do autor original de um mod que você editou.", "Η ισορροπία του παιχνιδιού είναι δική σας ευθύνη. Μην περιμένετε υποστήριξη από τον αρχικό δημιουργό ενός mod που έχετε επεξεργαστεί.",
        "Für die Spielbalance bist du selbst verantwortlich. Erwarte keinen Support vom ursprünglichen Autor eines Mods, den du bearbeitet hast.", "L'équilibre du jeu relève de votre responsabilité. N'attendez aucune assistance de l'auteur original d'un mod que vous avez modifié.", "L'équilibre du jeu est votre responsabilité. N'attendez aucun soutien de l'auteur original d'un mod que vous avez modifié.", "Za balans gry odpowiadasz samodzielnie. Nie oczekuj pomocy od autora moda, który został przez ciebie zmieniony.", "Відповідальність за баланс гри лежить на вас. Не очікуйте підтримки від автора мода, який ви змінили.";
    settings_hover: "Settings: game folder, mods and pilots folders, theme, language", "设置：游戏文件夹、模组和驾驶员文件夹、主题、语言", "設定：遊戲資料夾、模組與駕駛員資料夾、主題、語言", "設定：ゲームフォルダー、MODとパイロットのフォルダー、テーマ、言語", "설정: 게임 폴더, 모드 및 파일럿 폴더, 테마, 언어",
        "Ajustes: carpeta del juego, carpetas de mods y pilotos, tema, idioma", "Настройки: папка игры, папки модов и пилотов, тема, язык", "Configurações: pasta do jogo, pastas de mods e pilotos, tema, idioma", "Ρυθμίσεις: φάκελος παιχνιδιού, φάκελοι mod και πιλότων, θέμα, γλώσσα",
        "Einstellungen: Spielordner, Mod- und Pilotenordner, Design, Sprache", "Paramètres : dossier du jeu, dossiers des mods et des pilotes, thème, langue", "Paramètres : dossier du jeu, dossiers des mods et des pilotes, thème, langue", "Ustawienia: folder gry, foldery modów i pilotów, motyw, język", "Налаштування: тека гри, теки модів і пілотів, тема, мова";
    refresh: "Refresh", "刷新", "重新整理", "更新", "새로고침",
        "Actualizar", "Обновить", "Atualizar", "Ανανέωση",
        "Aktualisieren", "Actualiser", "Actualiser", "Odśwież", "Оновити";
    refresh_hover: "Read the game, mods and custom pilots folders again", "重新读取游戏、模组和自定义驾驶员文件夹", "重新讀取遊戲、模組與自訂駕駛員資料夾", "ゲーム、MOD、カスタムパイロットのフォルダーを読み直します", "게임, 모드, 사용자 지정 파일럿 폴더를 다시 읽습니다",
        "Volver a leer las carpetas del juego, de mods y de pilotos personalizados", "Заново прочитать папки игры, модов и пользовательских пилотов", "Reler as pastas do jogo, de mods e de pilotos personalizados", "Νέα ανάγνωση των φακέλων του παιχνιδιού, των mod και των προσαρμοσμένων πιλότων",
        "Spiel-, Mod- und eigenen Pilotenordner neu einlesen", "Relire les dossiers du jeu, des mods et des pilotes personnalisés", "Relire les dossiers du jeu, des mods et des pilotes personnalisés", "Wczytaj ponownie foldery gry, modów i własnych pilotów", "Перечитати теки гри, модів і власних пілотів";
    launch: "Launch", "启动游戏", "啟動遊戲", "ゲーム起動", "게임 실행",
        "Iniciar", "Запустить", "Iniciar", "Εκκίνηση",
        "Starten", "Lancer", "Démarrer", "Uruchom", "Запустити";
    launch_running: "Game running", "游戏运行中", "遊戲執行中", "ゲーム実行中", "게임 실행 중",
        "Juego en ejecución", "Игра запущена", "Jogo em execução", "Το παιχνίδι εκτελείται",
        "Spiel läuft", "Jeu en cours", "Jeu en cours", "Gra uruchomiona", "Гру запущено";
    launch_running_hover: "Close the game to launch again", "关闭游戏后才能再次启动", "關閉遊戲後才能再次啟動", "再び起動するにはゲームを閉じてください", "다시 실행하려면 게임을 닫으세요",
        "Cierra el juego para volver a iniciarlo", "Закройте игру, чтобы запустить её снова", "Feche o jogo para iniciar de novo", "Κλείστε το παιχνίδι για να το εκκινήσετε ξανά",
        "Schließe das Spiel, um es erneut zu starten", "Fermez le jeu pour le relancer", "Fermez le jeu pour le relancer", "Zamknij grę, aby uruchomić ją ponownie", "Закрийте гру, щоб запустити її знову";
    running_apply_at_launch: "The game is running. Changes to mods apply the next time you press Launch, after you close the game.", "游戏正在运行。模组改动将在你关闭游戏后，下次按「启动游戏」时生效。", "遊戲正在執行。模組變更會在你關閉遊戲後，下次按「啟動遊戲」時生效。", "ゲームが実行中です。MODの変更は、ゲームを閉じた後、次に「ゲーム起動」を押したときに反映されます。", "게임이 실행 중입니다. 모드 변경 사항은 게임을 닫은 뒤 다음에 「게임 실행」을 누를 때 적용됩니다.",
        "El juego está en ejecución. Los cambios en los mods se aplican la próxima vez que pulses Iniciar, después de cerrar el juego.", "Игра запущена. Изменения модов вступят в силу, когда вы в следующий раз нажмёте «Запустить», закрыв игру.", "O jogo está em execução. As mudanças nos mods valem na próxima vez que você clicar em Iniciar, depois de fechar o jogo.", "Το παιχνίδι εκτελείται. Οι αλλαγές στα mod εφαρμόζονται την επόμενη φορά που θα πατήσετε Εκκίνηση, αφού κλείσετε το παιχνίδι.",
        "Das Spiel läuft. Änderungen an Mods gelten beim nächsten Klick auf „Starten“, nachdem du das Spiel geschlossen hast.", "Le jeu est en cours. Les changements de mods s’appliqueront au prochain clic sur Lancer, après la fermeture du jeu.", "Le jeu est en cours. Les changements de mods s’appliqueront au prochain clic sur Démarrer, après la fermeture du jeu.", "Gra jest uruchomiona. Zmiany modów zadziałają przy następnym kliknięciu „Uruchom”, po zamknięciu gry.", "Гру запущено. Зміни модів набудуть чинності, коли ви наступного разу натиснете «Запустити», закривши гру.";
    running_apply_at_close: "The game is running. Changes to mods apply when you close the game.", "游戏正在运行。模组改动将在你关闭游戏时生效。", "遊戲正在執行。模組變更會在你關閉遊戲時生效。", "ゲームが実行中です。MODの変更は、ゲームを閉じると反映されます。", "게임이 실행 중입니다. 모드 변경 사항은 게임을 닫으면 적용됩니다.",
        "El juego está en ejecución. Los cambios en los mods se aplican cuando cierres el juego.", "Игра запущена. Изменения модов вступят в силу, когда вы закроете игру.", "O jogo está em execução. As mudanças nos mods valem quando você fechar o jogo.", "Το παιχνίδι εκτελείται. Οι αλλαγές στα mod εφαρμόζονται όταν κλείσετε το παιχνίδι.",
        "Das Spiel läuft. Änderungen an Mods gelten, sobald du das Spiel schließt.", "Le jeu est en cours. Les changements de mods s’appliqueront à la fermeture du jeu.", "Le jeu est en cours. Les changements de mods s’appliqueront à la fermeture du jeu.", "Gra jest uruchomiona. Zmiany modów zadziałają po zamknięciu gry.", "Гру запущено. Зміни модів набудуть чинності, коли ви закриєте гру.";
    launch_hover: "Deploy the ticked mods, then start the game", "部署勾选的模组，然后启动游戏", "部署勾選的模組，然後啟動遊戲", "チェックしたMODを配置してからゲームを起動します", "체크한 모드를 배포한 다음 게임을 시작합니다",
        "Instalar los mods marcados y abrir el juego", "Установить отмеченные моды и запустить игру", "Instalar os mods marcados e abrir o jogo", "Εγκατάσταση των επιλεγμένων mod και εκκίνηση του παιχνιδιού",
        "Angehakte Mods bereitstellen und das Spiel starten", "Installer les mods cochés, puis lancer le jeu", "Installer les mods cochés, puis lancer le jeu", "Zainstaluj zaznaczone mody i uruchom grę", "Встановити позначені моди й запустити гру";
    unsaved_launch_q: "Launch the game with unsaved changes?", "有未保存的修改，仍要启动游戏吗？", "有未儲存的修改，仍要啟動遊戲嗎？", "未保存の変更があります。ゲームを起動しますか？", "저장하지 않은 변경 사항이 있습니다. 그래도 게임을 실행할까요?",
        "¿Iniciar el juego con cambios sin guardar?", "Запустить игру с несохранёнными изменениями?", "Iniciar o jogo com alterações não salvas?", "Εκκίνηση του παιχνιδιού με μη αποθηκευμένες αλλαγές;",
        "Spiel mit ungespeicherten Änderungen starten?", "Lancer le jeu avec des modifications non enregistrées ?", "Lancer le jeu avec des modifications non enregistrées?", "Uruchomić grę z niezapisanymi zmianami?", "Запустити гру з незбереженими змінами?";
    unsaved_launch_warning: "Unsaved changes in the Mod Editor or a pilot's settings are not included in this run. Save or discard them first to use them.", "未保存的模组编辑或驾驶员设置修改不会包含在本次游戏中。如果要让它们生效，请先保存或放弃修改。", "未儲存的模組編輯或駕駛員設定修改不會包含在本次遊戲中。如果要讓它們生效，請先儲存或捨棄修改。", "MODエディターやパイロット設定の未保存の変更は、今回の起動には反映されません。反映するには、先に保存するか変更を破棄してください。", "모드 편집기 또는 파일럿 설정의 저장하지 않은 변경 사항은 이번 실행에 포함되지 않습니다. 적용하려면 먼저 저장하거나 변경 사항을 버리세요.",
        "Los cambios sin guardar del editor de mods o de los ajustes de un piloto no se incluyen en esta ejecución. Guárdalos o descártalos antes para usarlos.", "Несохранённые изменения в редакторе модов или настройках пилота не войдут в этот запуск. Сначала сохраните или отмените их.", "Alterações não salvas no Editor de mods ou nas configurações de um piloto não entram nesta execução. Salve ou descarte antes para usá-las.", "Οι μη αποθηκευμένες αλλαγές στον Επεξεργαστή mod ή στις ρυθμίσεις πιλότου δεν περιλαμβάνονται σε αυτή την εκτέλεση. Αποθηκεύστε ή απορρίψτε τις πρώτα.",
        "Nicht gespeicherte Änderungen im Mod-Editor oder in Piloteneinstellungen sind in diesem Lauf nicht enthalten. Speichere oder verwirf sie zuerst.", "Les changements non enregistrés de l'Éditeur de mods ou des réglages d'un pilote ne sont pas pris en compte. Enregistrez-les ou annulez-les d'abord.", "Les changements non enregistrés de l'Éditeur de mods ou des réglages d'un pilote ne sont pas pris en compte. Enregistrez-les ou annulez-les d'abord.", "Niezapisane zmiany w Edytorze modów lub ustawieniach pilota nie trafią do tego uruchomienia. Najpierw je zapisz lub odrzuć.", "Незбережені зміни в редакторі модів чи налаштуваннях пілота не ввійдуть у цей запуск. Спершу збережіть або відкиньте їх.";
    launch_anyway: "Launch anyway", "仍然启动", "仍然啟動", "このまま起動", "그대로 실행",
        "Iniciar igualmente", "Всё равно запустить", "Iniciar mesmo assim", "Εκκίνηση παρ' όλα αυτά",
        "Trotzdem starten", "Lancer quand même", "Démarrer quand même", "Uruchom mimo to", "Усе одно запустити";
    dismiss: "Dismiss", "关闭", "關閉", "閉じる", "닫기",
        "Cerrar", "Закрыть", "Dispensar", "Απόρριψη",
        "Schließen", "Fermer", "Fermer", "Zamknij", "Закрити";
    settings: "Settings", "设置", "設定", "設定", "설정",
        "Ajustes", "Настройки", "Configurações", "Ρυθμίσεις",
        "Einstellungen", "Paramètres", "Paramètres", "Ustawienia", "Налаштування";
    close: "Close", "关闭", "關閉", "閉じる", "닫기",
        "Cerrar", "Закрыть", "Fechar", "Κλείσιμο",
        "Schließen", "Fermer", "Fermer", "Zamknij", "Закрити";
    game_folder: "GAME FOLDER", "游戏文件夹", "遊戲資料夾", "ゲームフォルダー", "게임 폴더",
        "CARPETA DEL JUEGO", "ПАПКА ИГРЫ", "PASTA DO JOGO", "ΦΑΚΕΛΟΣ ΠΑΙΧΝΙΔΙΟΥ",
        "SPIELORDNER", "DOSSIER DU JEU", "DOSSIER DU JEU", "FOLDER GRY", "ТЕКА ГРИ";
    not_found_yet: "Not found yet", "尚未找到", "尚未找到", "まだ見つかりません", "아직 찾지 못함",
        "Aún no encontrada", "Пока не найдена", "Ainda não encontrada", "Δεν βρέθηκε ακόμη",
        "Noch nicht gefunden", "Pas encore trouvé", "Pas encore trouvé", "Jeszcze nie znaleziono", "Ще не знайдено";
    change: "Change…", "更改…", "變更…", "変更…", "변경…",
        "Cambiar…", "Изменить…", "Alterar…", "Αλλαγή…",
        "Ändern…", "Modifier…", "Modifier…", "Zmień…", "Змінити…";
    game_folder_hover: "Choose the folder that contains NDIV.exe", "选择包含 NDIV.exe 的文件夹", "選擇包含 NDIV.exe 的資料夾", "NDIV.exe があるフォルダーを選びます", "NDIV.exe가 있는 폴더를 선택합니다",
        "Elige la carpeta que contiene NDIV.exe", "Выберите папку, в которой находится NDIV.exe", "Escolha a pasta que contém NDIV.exe", "Επιλέξτε τον φάκελο που περιέχει το NDIV.exe",
        "Wähle den Ordner, der NDIV.exe enthält", "Choisissez le dossier qui contient NDIV.exe", "Choisissez le dossier qui contient NDIV.exe", "Wybierz folder zawierający NDIV.exe", "Виберіть теку, що містить NDIV.exe";
    mods_folder: "MODS FOLDER", "模组文件夹", "模組資料夾", "MODフォルダー", "모드 폴더",
        "CARPETA DE MODS", "ПАПКА МОДОВ", "PASTA DE MODS", "ΦΑΚΕΛΟΣ MOD",
        "MOD-ORDNER", "DOSSIER DES MODS", "DOSSIER DES MODS", "FOLDER MODÓW", "ТЕКА МОДІВ";
    mods_folder_hover: "Choose the folder your mods are built into", "选择模组构建输出的文件夹", "選擇模組建置輸出的資料夾", "MODのビルド先フォルダーを選びます", "모드를 빌드해 출력하는 폴더를 선택합니다",
        "Elige la carpeta donde se compilan tus mods", "Выберите папку, в которую собираются ваши моды", "Escolha a pasta onde seus mods são compilados", "Επιλέξτε τον φάκελο στον οποίο δημιουργούνται τα mod σας",
        "Wähle den Ordner, in den deine Mods gebaut werden", "Choisissez le dossier où vos mods sont générés", "Choisissez le dossier où vos mods sont générés", "Wybierz folder, do którego budowane są twoje mody", "Виберіть теку, куди збираються ваші моди";
    use_default: "Use default", "使用默认", "使用預設", "既定に戻す", "기본값 사용",
        "Predeterminada", "По умолчанию", "Usar padrão", "Προεπιλογή",
        "Standard", "Par défaut", "Par défaut", "Domyślny", "Типова";
    default_mods_hover: "Use the store folder beside the manager", "使用管理器旁边的 store 文件夹", "使用管理器旁邊的 store 資料夾", "マネージャーと同じ場所の store フォルダーを使います", "매니저 옆의 store 폴더를 사용합니다",
        "Usar la carpeta store junto al gestor", "Использовать папку store рядом с менеджером", "Usar a pasta store ao lado do gerenciador", "Χρήση του φακέλου store δίπλα στον διαχειριστή",
        "Den Ordner store neben dem Manager verwenden", "Utiliser le dossier store à côté du gestionnaire", "Utiliser le dossier store à côté du gestionnaire", "Użyj folderu store obok menedżera", "Використовувати теку store поруч із менеджером";
    pilots_folder: "CUSTOM PILOTS FOLDER", "自定义驾驶员文件夹", "自訂駕駛員資料夾", "カスタムパイロットのフォルダー", "사용자 지정 파일럿 폴더",
        "CARPETA DE PILOTOS PERSONALIZADOS", "ПАПКА ПОЛЬЗОВАТЕЛЬСКИХ ПИЛОТОВ", "PASTA DE PILOTOS PERSONALIZADOS", "ΦΑΚΕΛΟΣ ΠΡΟΣΑΡΜΟΣΜΕΝΩΝ ΠΙΛΟΤΩΝ",
        "ORDNER FÜR EIGENE PILOTEN", "DOSSIER DES PILOTES PERSONNALISÉS", "DOSSIER DES PILOTES PERSONNALISÉS", "FOLDER WŁASNYCH PILOTÓW", "ТЕКА ВЛАСНИХ ПІЛОТІВ";
    pilots_folder_hover: "Choose the folder your .glb models are in", "选择存放 .glb 模型的文件夹", "選擇存放 .glb 模型的資料夾", ".glb モデルがあるフォルダーを選びます", ".glb 모델이 있는 폴더를 선택합니다",
        "Elige la carpeta donde están tus modelos .glb", "Выберите папку с вашими моделями .glb", "Escolha a pasta onde estão seus modelos .glb", "Επιλέξτε τον φάκελο με τα μοντέλα .glb",
        "Wähle den Ordner mit deinen .glb-Modellen", "Choisissez le dossier contenant vos modèles .glb", "Choisissez le dossier contenant vos modèles .glb", "Wybierz folder z twoimi modelami .glb", "Виберіть теку з вашими моделями .glb";
    default_pilots_hover: "Use the custom_pilots folder beside the manager", "使用管理器旁边的 custom_pilots 文件夹", "使用管理器旁邊的 custom_pilots 資料夾", "マネージャーと同じ場所の custom_pilots フォルダーを使います", "매니저 옆의 custom_pilots 폴더를 사용합니다",
        "Usar la carpeta custom_pilots junto al gestor", "Использовать папку custom_pilots рядом с менеджером", "Usar a pasta custom_pilots ao lado do gerenciador", "Χρήση του φακέλου custom_pilots δίπλα στον διαχειριστή",
        "Den Ordner custom_pilots neben dem Manager verwenden", "Utiliser le dossier custom_pilots à côté du gestionnaire", "Utiliser le dossier custom_pilots à côté du gestionnaire", "Użyj folderu custom_pilots obok menedżera", "Використовувати теку custom_pilots поруч із менеджером";
    theme: "THEME", "主题", "主題", "テーマ", "테마",
        "TEMA", "ТЕМА", "TEMA", "ΘΕΜΑ",
        "DESIGN", "THÈME", "THÈME", "MOTYW", "ТЕМА";
    theme_system: "System", "跟随系统", "跟隨系統", "システム", "시스템 설정",
        "Sistema", "Системная", "Sistema", "Συστήματος",
        "System", "Système", "Système", "Systemowy", "Системна";
    theme_light: "Light", "浅色", "淺色", "ライト", "라이트",
        "Claro", "Светлая", "Claro", "Φωτεινό",
        "Hell", "Clair", "Clair", "Jasny", "Світла";
    theme_dark: "Dark", "深色", "深色", "ダーク", "다크",
        "Oscuro", "Тёмная", "Escuro", "Σκοτεινό",
        "Dunkel", "Sombre", "Sombre", "Ciemny", "Темна";
    language: "LANGUAGE", "语言", "語言", "言語", "언어",
        "IDIOMA", "ЯЗЫК", "IDIOMA", "ΓΛΩΣΣΑ",
        "SPRACHE", "LANGUE", "LANGUE", "JĘZYK", "МОВА";
    language_system: "System", "跟随系统", "跟隨系統", "システム", "시스템 설정",
        "Sistema", "Системный", "Sistema", "Συστήματος",
        "System", "Système", "Système", "Systemowy", "Системна";
    done: "Done", "完成", "完成", "完了", "완료",
        "Listo", "Готово", "Concluído", "Τέλος",
        "Fertig", "Terminé", "Terminé", "Gotowe", "Готово";
    delete_permanent: "This cannot be undone. The files are permanently deleted, not moved to the Recycle Bin.", "此操作无法撤销。文件会被永久删除，不会移到回收站。", "此操作無法復原。檔案會被永久刪除，不會移到資源回收筒。", "この操作は元に戻せません。ファイルはごみ箱に移されず、完全に削除されます。", "이 작업은 되돌릴 수 없습니다. 파일은 휴지통으로 이동하지 않고 영구적으로 삭제됩니다.",
        "No se puede deshacer. Los archivos se eliminan de forma permanente, no van a la Papelera de reciclaje.", "Это действие нельзя отменить. Файлы удаляются безвозвратно, а не перемещаются в корзину.", "Não é possível desfazer. Os arquivos são excluídos permanentemente, sem ir para a Lixeira.", "Η ενέργεια δεν αναιρείται. Τα αρχεία διαγράφονται οριστικά και δεν μεταφέρονται στον Κάδο ανακύκλωσης.",
        "Das kann nicht rückgängig gemacht werden. Die Dateien werden endgültig gelöscht und nicht in den Papierkorb verschoben.", "Cette action est irréversible. Les fichiers sont supprimés définitivement, sans passer par la corbeille.", "Cette action est irréversible. Les fichiers sont supprimés définitivement, sans passer par la corbeille.", "Tej operacji nie można cofnąć. Pliki są usuwane trwale, bez przenoszenia do Kosza.", "Цю дію не можна скасувати. Файли видаляються назавжди, а не переміщуються до кошика.";
    delete: "Delete", "删除", "刪除", "削除", "삭제",
        "Eliminar", "Удалить", "Excluir", "Διαγραφή",
        "Löschen", "Supprimer", "Supprimer", "Usuń", "Видалити";
    cancel: "Cancel", "取消", "取消", "キャンセル", "취소",
        "Cancelar", "Отмена", "Cancelar", "Άκυρο",
        "Abbrechen", "Annuler", "Annuler", "Anuluj", "Скасувати";
    watching: "watching for new builds", "正在监视新构建", "正在監看新建置", "新しいビルドを監視中", "새 빌드 감시 중",
        "vigilando nuevas compilaciones", "отслеживаются новые сборки", "monitorando novas compilações", "παρακολούθηση νέων εκδόσεων",
        "wartet auf neue Builds", "surveillance des nouvelles versions", "surveillance des nouvelles versions", "oczekiwanie na nowe kompilacje", "відстеження нових збірок";
    not_watching: "not watching", "未在监视", "未在監看", "監視していません", "감시하지 않음",
        "sin vigilar", "не отслеживается", "sem monitoramento", "χωρίς παρακολούθηση",
        "keine Überwachung", "aucune surveillance", "aucune surveillance", "brak nadzoru", "не відстежується";
    game_running: "game running", "游戏运行中", "遊戲執行中", "ゲーム実行中", "게임 실행 중",
        "juego en ejecución", "игра запущена", "jogo em execução", "το παιχνίδι εκτελείται",
        "Spiel läuft", "jeu en cours", "jeu en cours", "gra uruchomiona", "гру запущено";

    // The mod list and the pane beside it.
    all_fields: "All fields", "所有字段", "所有欄位", "すべての項目", "모든 필드",
        "Todos los campos", "Все поля", "Todos os campos", "Όλα τα πεδία",
        "Alle Felder", "Tous les champs", "Tous les champs", "Wszystkie pola", "Усі поля";
    field_name: "Name", "名称", "名稱", "名前", "이름",
        "Nombre", "Название", "Nome", "Όνομα",
        "Name", "Nom", "Nom", "Nazwa", "Назва";
    field_version: "Version", "版本", "版本", "バージョン", "버전",
        "Versión", "Версия", "Versão", "Έκδοση",
        "Version", "Version", "Version", "Wersja", "Версія";
    field_game_version: "Game version", "游戏版本", "遊戲版本", "ゲームバージョン", "게임 버전",
        "Versión del juego", "Версия игры", "Versão do jogo", "Έκδοση παιχνιδιού",
        "Spielversion", "Version du jeu", "Version du jeu", "Wersja gry", "Версія гри";
    field_author: "Author", "作者", "作者", "作者", "제작자",
        "Autor", "Автор", "Autor", "Δημιουργός",
        "Autor", "Auteur", "Auteur", "Autor", "Автор";
    hint_all: "Filter mods: name, version, game version, author…", "筛选模组：名称、版本、游戏版本、作者…", "篩選模組：名稱、版本、遊戲版本、作者…", "MODを絞り込み：名前、バージョン、ゲームバージョン、作者…", "모드 필터: 이름, 버전, 게임 버전, 제작자…",
        "Filtrar mods: nombre, versión, versión del juego, autor…", "Фильтр модов: название, версия, версия игры, автор…", "Filtrar mods: nome, versão, versão do jogo, autor…", "Φίλτρο mod: όνομα, έκδοση, έκδοση παιχνιδιού, δημιουργός…",
        "Mods filtern: Name, Version, Spielversion, Autor…", "Filtrer les mods : nom, version, version du jeu, auteur…", "Filtrer les mods : nom, version, version du jeu, auteur…", "Filtruj mody: nazwa, wersja, wersja gry, autor…", "Фільтр модів: назва, версія, версія гри, автор…";
    hint_name: "Filter by name…", "按名称筛选…", "依名稱篩選…", "名前で絞り込み…", "이름으로 필터…",
        "Filtrar por nombre…", "Фильтр по названию…", "Filtrar por nome…", "Φίλτρο κατά όνομα…",
        "Nach Name filtern…", "Filtrer par nom…", "Filtrer par nom…", "Filtruj po nazwie…", "Фільтр за назвою…";
    hint_version: "Filter by mod version…", "按模组版本筛选…", "依模組版本篩選…", "MODのバージョンで絞り込み…", "모드 버전으로 필터…",
        "Filtrar por versión del mod…", "Фильтр по версии мода…", "Filtrar por versão do mod…", "Φίλτρο κατά έκδοση mod…",
        "Nach Mod-Version filtern…", "Filtrer par version du mod…", "Filtrer par version du mod…", "Filtruj po wersji moda…", "Фільтр за версією мода…";
    hint_game_version: "Filter by game version, such as 0.7…", "按游戏版本筛选，例如 0.7…", "依遊戲版本篩選，例如 0.7…", "ゲームバージョンで絞り込み（例：0.7）…", "게임 버전으로 필터(예: 0.7)…",
        "Filtrar por versión del juego, p. ej. 0.7…", "Фильтр по версии игры, например 0.7…", "Filtrar por versão do jogo, como 0.7…", "Φίλτρο κατά έκδοση παιχνιδιού, π.χ. 0.7…",
        "Nach Spielversion filtern, z. B. 0.7…", "Filtrer par version du jeu, par exemple 0.7…", "Filtrer par version du jeu, par exemple 0.7…", "Filtruj po wersji gry, np. 0.7…", "Фільтр за версією гри, наприклад 0.7…";
    hint_author: "Filter by author…", "按作者筛选…", "依作者篩選…", "作者で絞り込み…", "제작자로 필터…",
        "Filtrar por autor…", "Фильтр по автору…", "Filtrar por autor…", "Φίλτρο κατά δημιουργό…",
        "Nach Autor filtern…", "Filtrer par auteur…", "Filtrer par auteur…", "Filtruj po autorze…", "Фільтр за автором…";
    edit: "Edit", "编辑", "編輯", "編集", "편집",
        "Editar", "Изменить", "Editar", "Επεξεργασία",
        "Bearbeiten", "Modifier", "Modifier", "Edytuj", "Редагувати";
    edit_hover: "Open in Mod Editor", "在模组编辑器中打开", "在模組編輯器中開啟", "MODエディターで開きます", "모드 편집기에서 열기",
        "Abrir en el Editor de mods", "Открыть в редакторе модов", "Abrir no Editor de mods", "Άνοιγμα στον Επεξεργαστή mod",
        "Im Mod-Editor öffnen", "Ouvrir dans l'éditeur de mods", "Ouvrir dans l'éditeur de mods", "Otwórz w edytorze modów", "Відкрити в редакторі модів";
    edit_disabled_hover: "This mod has no gun or shield to edit", "此模组没有可编辑的枪械或盾牌", "此模組沒有可編輯的槍械或盾牌", "このMODには編集できる銃やシールドがありません", "이 모드에는 편집할 총기나 방패가 없습니다",
        "Este mod no tiene ningún arma ni escudo que editar", "В этом моде нет оружия или щита для редактирования", "Este mod não tem arma nem escudo para editar", "Αυτό το mod δεν έχει όπλο ή ασπίδα για επεξεργασία",
        "Dieser Mod hat keine Waffe und keinen Schild zum Bearbeiten", "Ce mod n'a ni arme ni bouclier à modifier", "Ce mod n'a ni arme ni bouclier à modifier", "Ten mod nie ma broni ani tarczy do edycji", "У цьому моді немає зброї чи щита для редагування";
    open_location: "Open file location", "打开文件所在位置", "開啟檔案位置", "ファイルの場所を開く", "파일 위치 열기",
        "Abrir ubicación del archivo", "Открыть расположение файла", "Abrir local do arquivo", "Άνοιγμα θέσης αρχείου",
        "Dateispeicherort öffnen", "Ouvrir l'emplacement du fichier", "Ouvrir l'emplacement du fichier", "Otwórz lokalizację pliku", "Відкрити розташування файлу";
    select_all: "Select all", "全选", "全選", "すべて選択", "모두 선택",
        "Seleccionar todo", "Выбрать все", "Selecionar tudo", "Επιλογή όλων",
        "Alle auswählen", "Tout sélectionner", "Tout sélectionner", "Zaznacz wszystko", "Вибрати все";
    deselect_all: "Deselect all", "取消全选", "取消全選", "選択をすべて解除", "모두 선택 해제",
        "Deseleccionar todo", "Снять выделение", "Desmarcar tudo", "Αποεπιλογή όλων",
        "Auswahl aufheben", "Tout désélectionner", "Tout désélectionner", "Odznacz wszystko", "Зняти виділення";
    disable: "Disable", "停用", "停用", "無効にする", "비활성화",
        "Desactivar", "Отключить", "Desativar", "Απενεργοποίηση",
        "Deaktivieren", "Désactiver", "Désactiver", "Wyłącz", "Вимкнути";
    enable: "Enable", "启用", "啟用", "有効にする", "활성화",
        "Activar", "Включить", "Ativar", "Ενεργοποίηση",
        "Aktivieren", "Activer", "Activer", "Włącz", "Увімкнути";
    installed: "INSTALLED", "已安装", "已安裝", "インストール済み", "설치됨",
        "INSTALADOS", "УСТАНОВЛЕННЫЕ", "INSTALADOS", "ΕΓΚΑΤΕΣΤΗΜΕΝΑ",
        "INSTALLIERT", "INSTALLÉS", "INSTALLÉS", "ZAINSTALOWANE", "ВСТАНОВЛЕНІ";
    filter_field_hover: "What the filter box searches", "筛选框搜索的内容", "篩選框搜尋的內容", "絞り込み欄の検索対象", "필터 상자에서 검색할 항목",
        "En qué busca el cuadro de filtro", "По каким полям ищет фильтр", "O que a caixa de filtro pesquisa", "Τι αναζητά το πεδίο φίλτρου",
        "Was das Filterfeld durchsucht", "Ce que le filtre recherche", "Ce que le filtre recherche", "Co przeszukuje pole filtra", "Що шукає поле фільтра";
    col_name: "NAME", "名称", "名稱", "名前", "이름",
        "NOMBRE", "НАЗВАНИЕ", "NOME", "ΟΝΟΜΑ",
        "NAME", "NOM", "NOM", "NAZWA", "НАЗВА";
    col_version: "VERSION", "版本", "版本", "版", "버전",
        "VERSIÓN", "ВЕРСИЯ", "VERSÃO", "ΕΚΔΟΣΗ",
        "VERSION", "VERSION", "VERSION", "WERSJA", "ВЕРСІЯ";
    col_game: "GAME", "游戏版本", "遊戲版本", "対応版", "게임",
        "JUEGO", "ИГРА", "JOGO", "ΠΑΙΧΝΙΔΙ",
        "SPIEL", "JEU", "JEU", "GRA", "ГРА";
    col_author: "AUTHOR", "作者", "作者", "作者", "제작자",
        "AUTOR", "АВТОР", "AUTOR", "ΔΗΜΙΟΥΡΓΟΣ",
        "AUTOR", "AUTEUR", "AUTEUR", "AUTOR", "АВТОР";
    col_added: "ADDED", "添加日期", "新增日期", "追加日", "추가일",
        "AÑADIDO", "ДОБАВЛЕН", "ADICIONADO", "ΠΡΟΣΘΗΚΗ",
        "HINZUGEFÜGT", "AJOUTÉ", "AJOUTÉ", "DODANO", "ДОДАНО";
    col_format: "FORMAT", "格式", "格式", "形式", "형식",
        "FORMATO", "ФОРМАТ", "FORMATO", "ΜΟΡΦΗ",
        "FORMAT", "FORMAT", "FORMAT", "FORMAT", "ФОРМАТ";
    not_in_mods_folder: "NOT IN MODS FOLDER", "不在模组文件夹中", "不在模組資料夾中", "MODフォルダーにありません", "모드 폴더에 없음",
        "NO ESTÁ EN LA CARPETA DE MODS", "НЕТ В ПАПКЕ МОДОВ", "FORA DA PASTA DE MODS", "ΕΚΤΟΣ ΦΑΚΕΛΟΥ MOD",
        "NICHT IM MOD-ORDNER", "ABSENT DU DOSSIER DES MODS", "ABSENT DU DOSSIER DES MODS", "BRAK W FOLDERZE MODÓW", "НЕМАЄ В ТЕЦІ МОДІВ";
    no_new_mods: "No new mods in this folder", "此文件夹中没有新模组", "此資料夾中沒有新模組", "このフォルダーに新しいMODはありません", "이 폴더에 새 모드가 없습니다",
        "No hay mods nuevos en esta carpeta", "В этой папке нет новых модов", "Não há mods novos nesta pasta", "Δεν υπάρχουν νέα mod σε αυτόν τον φάκελο",
        "Keine neuen Mods in diesem Ordner", "Aucun nouveau mod dans ce dossier", "Aucun nouveau mod dans ce dossier", "Brak nowych modów w tym folderze", "У цій теці немає нових модів";
    package_scripts: "This folder also has scripts or an override.cfg. The manager does not install them, so some features may be missing.", "此文件夹还包含脚本或 override.cfg。管理器不会安装它们，因此部分功能可能缺失。", "此資料夾還包含指令碼或 override.cfg。管理器不會安裝它們，因此部分功能可能缺少。", "このフォルダーにはスクリプトまたは override.cfg もあります。マネージャーはインストールしないため、一部の機能が使えない場合があります。", "이 폴더에는 스크립트나 override.cfg도 있습니다. 관리자는 설치하지 않으므로 일부 기능이 없을 수 있습니다.",
        "Esta carpeta también tiene scripts o un override.cfg. El gestor no los instala, así que pueden faltar funciones.", "В этой папке есть также скрипты или override.cfg. Менеджер их не устанавливает, поэтому части функций может не хватать.", "Esta pasta também tem scripts ou um override.cfg. O gerenciador não os instala, então alguns recursos podem faltar.", "Ο φάκελος έχει και script ή override.cfg. Ο διαχειριστής δεν τα εγκαθιστά, οπότε ίσως λείπουν λειτουργίες.",
        "Dieser Ordner enthält auch Skripte oder eine override.cfg. Der Manager installiert sie nicht, daher können Funktionen fehlen.", "Ce dossier contient aussi des scripts ou un override.cfg. Le gestionnaire ne les installe pas ; des fonctions peuvent manquer.", "Ce dossier contient aussi des scripts ou un override.cfg. Le gestionnaire ne les installe pas; des fonctions peuvent manquer.", "Ten folder zawiera też skrypty lub override.cfg. Menedżer ich nie instaluje, więc części funkcji może brakować.", "У цій теці є також скрипти або override.cfg. Менеджер їх не встановлює, тож деяких функцій може бракувати.";
    badge_missing: "MISSING", "缺失", "缺少", "不足", "누락",
        "FALTA", "НЕТ ФАЙЛА", "AUSENTE", "ΛΕΙΠΕΙ",
        "FEHLT", "MANQUANT", "MANQUANT", "BRAK", "ВІДСУТНІЙ";
    missing_hover: "Ticked, but not in the mods folder right now. Click to untick it.", "已勾选，但目前不在模组文件夹中。点击可取消勾选。", "已勾選，但目前不在模組資料夾中。點一下可取消勾選。", "チェックされていますが、現在MODフォルダーにありません。クリックするとチェックを外します。", "체크되어 있지만 지금 모드 폴더에 없습니다. 클릭하면 체크가 해제됩니다.",
        "Marcado, pero ahora mismo no está en la carpeta de mods. Haz clic para desmarcarlo.", "Отмечен, но сейчас отсутствует в папке модов. Нажмите, чтобы снять отметку.", "Marcado, mas não está na pasta de mods agora. Clique para desmarcar.", "Επιλεγμένο, αλλά δεν βρίσκεται τώρα στον φάκελο mod. Κάντε κλικ για αποεπιλογή.",
        "Angehakt, aber gerade nicht im Mod-Ordner. Klicke, um den Haken zu entfernen.", "Coché, mais absent du dossier des mods pour le moment. Cliquez pour le décocher.", "Coché, mais absent du dossier des mods pour le moment. Cliquez pour le décocher.", "Zaznaczony, ale teraz nie ma go w folderze modów. Kliknij, aby odznaczyć.", "Позначений, але зараз його немає в теці модів. Натисніть, щоб зняти позначку.";
    mods_header: "MODS", "模组", "模組", "MOD", "모드",
        "MODS", "МОДЫ", "MODS", "ΤΡΟΠΟΠΟΙΗΣΕΙΣ",
        "MODS", "MODS", "MODS", "MODY", "МОДИ";
    no_mods: "No mods yet.", "还没有模组。", "還沒有模組。", "MODはまだありません。", "아직 모드가 없습니다.",
        "Todavía no hay mods.", "Модов пока нет.", "Ainda não há mods.", "Δεν υπάρχουν mod ακόμη.",
        "Noch keine Mods.", "Aucun mod pour l'instant.", "Aucun mod pour l'instant.", "Nie ma jeszcze modów.", "Модів ще немає.";
    drop_mod: "Drop a .zip or mod folder onto this window to add one.", "将 .zip 或模组文件夹拖到此窗口即可添加。", "將 .zip 或模組資料夾拖到此視窗即可新增。", ".zip かMODフォルダーをこのウィンドウにドロップすると追加できます。", ".zip 또는 모드 폴더를 이 창에 끌어다 놓으면 추가됩니다.",
        "Arrastra un .zip o una carpeta de mod a esta ventana para añadirlo.", "Перетащите в это окно .zip или папку мода, чтобы добавить его.", "Arraste um .zip ou uma pasta de mod para esta janela para adicioná-lo.", "Σύρετε ένα .zip ή έναν φάκελο mod σε αυτό το παράθυρο για προσθήκη.",
        "Ziehe eine .zip oder einen Mod-Ordner auf dieses Fenster, um ihn hinzuzufügen.", "Glissez un .zip ou un dossier de mod sur cette fenêtre pour l'ajouter.", "Glissez un .zip ou un dossier de mod sur cette fenêtre pour l'ajouter.", "Upuść plik .zip lub folder moda na to okno, aby go dodać.", "Перетягніть .zip або теку мода в це вікно, щоб додати його.";
    badge_needs: "NEEDS A MOD", "缺少依赖", "缺少相依模組", "必要MODなし", "필요 모드 없음",
        "NECESITA UN MOD", "НУЖЕН МОД", "PRECISA DE UM MOD", "ΧΡΕΙΑΖΕΤΑΙ MOD",
        "BRAUCHT EINEN MOD", "MOD REQUIS", "MOD REQUIS", "WYMAGA MODA", "ПОТРІБЕН МОД";
    badge_waiting: "WAITING", "等待中", "等待中", "待機中", "대기 중",
        "EN ESPERA", "ОЖИДАНИЕ", "AGUARDANDO", "ΣΕ ΑΝΑΜΟΝΗ",
        "WARTET", "EN ATTENTE", "EN ATTENTE", "CZEKA", "ОЧІКУЄ";
    badge_used: "USED", "生效", "生效", "使用", "사용됨",
        "EN USO", "ДЕЙСТВУЕТ", "EM USO", "ΣΕ ΧΡΗΣΗ",
        "AKTIV", "UTILISÉ", "UTILISÉ", "UŻYWANY", "ДІЄ";
    badge_overwritten: "OVERWRITTEN", "被覆盖", "被覆寫", "上書き", "덮어씀",
        "SOBRESCRITO", "ПЕРЕЗАПИСАН", "SOBRESCRITO", "ΑΝΤΙΚΑΤΑΣΤΑΘΗΚΕ",
        "ÜBERSCHRIEBEN", "REMPLACÉ", "REMPLACÉ", "NADPISANY", "ПЕРЕЗАПИСАНО";
    badge_partly_overwritten: "PARTLY OVERWRITTEN", "部分被覆盖", "部分被覆寫", "一部上書き", "일부 덮어씀",
        "SOBRESCRITO EN PARTE", "ЧАСТИЧНО ПЕРЕЗАПИСАН", "SOBRESCRITO EM PARTE", "ΜΕΡΙΚΩΣ ΑΝΤΙΚΑΤΑΣΤΑΘΗΚΕ",
        "TEILWEISE ÜBERSCHRIEBEN", "PARTIELLEMENT REMPLACÉ", "PARTIELLEMENT REMPLACÉ", "CZĘŚCIOWO NADPISANY", "ЧАСТКОВО ПЕРЕЗАПИСАНО";
    conflicts_details: "Show details", "查看详情", "檢視詳細資訊", "詳細を表示", "자세히 보기",
        "Ver detalles", "Подробнее", "Ver detalhes", "Λεπτομέρειες",
        "Details anzeigen", "Afficher les détails", "Afficher les détails", "Pokaż szczegóły", "Показати подробиці";
    conflicts_order_known: "Mods are in load order. To make a mod win, move it lower in the game's MODS menu, then restart the game.", "模组按加载顺序排列。要让某个模组生效，请在游戏的 MODS 菜单中将其下移，然后重启游戏。", "模組依載入順序排列。要讓某個模組生效，請在遊戲的 MODS 選單中將其下移，然後重新啟動遊戲。", "MODは読み込み順に並んでいます。優先したいMODは、ゲームの MODS メニューで下に移動してからゲームを再起動してください。", "모드는 로드 순서대로 표시됩니다. 우선할 모드를 게임의 MODS 메뉴에서 아래로 옮긴 다음 게임을 다시 시작하세요.",
        "Los mods están en orden de carga. Para que un mod gane, bájalo en el menú MODS del juego y reinicia el juego.", "Моды показаны в порядке загрузки. Чтобы мод взял верх, переместите его ниже в меню MODS игры и перезапустите игру.", "Os mods estão na ordem de carregamento. Para um mod prevalecer, mova-o para baixo no menu MODS do jogo e reinicie o jogo.", "Τα mod εμφανίζονται με τη σειρά φόρτωσης. Για να υπερισχύσει ένα mod, μετακινήστε το πιο κάτω στο μενού MODS του παιχνιδιού και κάντε επανεκκίνηση.",
        "Die Mods stehen in Ladereihenfolge. Damit ein Mod gewinnt, verschiebe ihn im MODS-Menü des Spiels nach unten und starte das Spiel neu.", "Les mods sont dans l'ordre de chargement. Pour qu'un mod l'emporte, descendez-le dans le menu MODS du jeu, puis redémarrez le jeu.", "Les mods sont dans l'ordre de chargement. Pour qu'un mod l'emporte, descendez-le dans le menu MODS du jeu, puis redémarrez le jeu.", "Mody są w kolejności wczytywania. Aby mod wygrał, przesuń go niżej w menu MODS gry, a potem uruchom grę ponownie.", "Моди подано в порядку завантаження. Щоб мод переміг, перемістіть його нижче в меню MODS гри та перезапустіть гру.";
    conflicts_order_unknown: "Some of these mods are not in the game's MODS list yet, so which one wins is not known. It will be the lowest one.", "部分模组尚未出现在游戏的 MODS 列表中，因此还不知道哪个会生效。最靠下的模组会生效。", "部分模組尚未出現在遊戲的 MODS 清單中，因此還不知道哪個會生效。最下方的模組會生效。", "まだゲームの MODS 一覧にないMODがあるため、どれが優先されるかは不明です。一番下のMODが優先されます。", "아직 게임의 MODS 목록에 없는 모드가 있어 어느 모드가 우선할지 알 수 없습니다. 가장 아래에 있는 모드가 우선합니다.",
        "Algunos de estos mods aún no están en la lista MODS del juego, así que no se sabe cuál gana. Ganará el que quede más abajo.", "Некоторых из этих модов ещё нет в списке MODS игры, поэтому неизвестно, какой возьмёт верх. Победит самый нижний.", "Alguns destes mods ainda não estão na lista MODS do jogo, então não se sabe qual prevalece. Será o que ficar mais abaixo.", "Μερικά από αυτά τα mod δεν βρίσκονται ακόμη στη λίστα MODS του παιχνιδιού, οπότε δεν είναι γνωστό ποιο υπερισχύει. Θα υπερισχύσει το χαμηλότερο.",
        "Einige dieser Mods stehen noch nicht in der MODS-Liste des Spiels, daher ist unbekannt, welcher gewinnt. Es wird der unterste sein.", "Certains de ces mods ne figurent pas encore dans la liste MODS du jeu : on ignore lequel l'emportera. Ce sera le plus bas.", "Certains de ces mods ne figurent pas encore dans la liste MODS du jeu : on ignore lequel l'emportera. Ce sera le plus bas.", "Niektórych z tych modów nie ma jeszcze na liście MODS gry, więc nie wiadomo, który wygra. Będzie to ten najniższy.", "Деяких із цих модів ще немає в списку MODS гри, тому невідомо, який переможе. Переможе найнижчий.";
    whole_file: "whole file", "整个文件", "整個檔案", "ファイル全体", "전체 파일",
        "archivo completo", "весь файл", "arquivo inteiro", "ολόκληρο το αρχείο",
        "ganze Datei", "fichier entier", "fichier entier", "cały plik", "увесь файл";
    patch_removed: "removed", "已移除", "已移除", "削除", "제거됨",
        "eliminado", "удалено", "removido", "αφαιρέθηκε",
        "entfernt", "supprimé", "supprimé", "usunięto", "вилучено";
    badge_conflict: "CONFLICT", "冲突", "衝突", "競合", "충돌",
        "CONFLICTO", "КОНФЛИКТ", "CONFLITO", "ΣΥΓΚΡΟΥΣΗ",
        "KONFLIKT", "CONFLIT", "CONFLIT", "KONFLIKT", "КОНФЛІКТ";
    no_description: "(no description)", "（无描述）", "（無說明）", "（説明なし）", "(설명 없음)",
        "(sin descripción)", "(нет описания)", "(sem descrição)", "(χωρίς περιγραφή)",
        "(keine Beschreibung)", "(aucune description)", "(aucune description)", "(brak opisu)", "(без опису)";
    no_mod_match: "No mods match the filter.", "没有符合筛选条件的模组。", "沒有符合篩選條件的模組。", "条件に合うMODはありません。", "필터와 일치하는 모드가 없습니다.",
        "Ningún mod coincide con el filtro.", "Нет модов, подходящих под фильтр.", "Nenhum mod corresponde ao filtro.", "Κανένα mod δεν ταιριάζει με το φίλτρο.",
        "Keine Mods passen zum Filter.", "Aucun mod ne correspond au filtre.", "Aucun mod ne correspond au filtre.", "Żaden mod nie pasuje do filtra.", "Жоден мод не відповідає фільтру.";
    badge_junction: "JUNCTION", "目录联接", "目錄連接", "ジャンクション", "정션",
        "UNIÓN", "СОЕДИНЕНИЕ", "JUNÇÃO", "JUNCTION",
        "JUNCTION", "JONCTION", "JONCTION", "ZŁĄCZE", "З'ЄДНАННЯ";
    badge_hardlink: "HARDLINK", "硬链接", "硬連結", "ハードリンク", "하드 링크",
        "ENLACE FÍSICO", "ЖЁСТКАЯ ССЫЛКА", "LINK FÍSICO", "HARDLINK",
        "HARDLINK", "LIEN PHYSIQUE", "LIEN PHYSIQUE", "DOWIĄZANIE", "ЖОРСТКЕ ПОСИЛАННЯ";
    badge_copy: "COPY", "副本", "副本", "コピー", "복사본",
        "COPIA", "КОПИЯ", "CÓPIA", "ΑΝΤΙΓΡΑΦΟ",
        "KOPIE", "COPIE", "COPIE", "KOPIA", "КОПІЯ";
    added_by_hand_hover: "This mod is not managed by the mod manager.", "此模组不由模组管理器管理。", "此模組不由模組管理員管理。", "このMODはMODマネージャーの管理対象外です。", "이 모드는 모드 관리자가 관리하지 않습니다.",
        "Este mod no está gestionado por el gestor de mods.", "Этот мод не управляется менеджером модов.", "Este mod não é gerenciado pelo gerenciador de mods.", "Αυτό το mod δεν το διαχειρίζεται ο διαχειριστής mod.",
        "Dieser Mod wird nicht vom Mod-Manager verwaltet.", "Ce mod n'est pas géré par le gestionnaire de mods.", "Ce mod n'est pas géré par le gestionnaire de mods.", "Ten mod nie jest zarządzany przez menedżera modów.", "Цей мод не керується менеджером модів.";
    conflicts_header: "CONFLICTS", "冲突", "衝突", "競合", "충돌",
        "CONFLICTOS", "КОНФЛИКТЫ", "CONFLITOS", "ΣΥΓΚΡΟΥΣΕΙΣ",
        "KONFLIKTE", "CONFLITS", "CONFLITS", "KONFLIKTY", "КОНФЛІКТИ";
    no_conflicts: "   No conflicts between the mods that are on.", "   已启用的模组之间没有冲突。", "   已啟用的模組之間沒有衝突。", "   有効なMODの間に競合はありません。", "   활성화된 모드 간에 충돌이 없습니다.",
        "   No hay conflictos entre los mods activados.", "   Между включёнными модами конфликтов нет.", "   Não há conflitos entre os mods ativados.", "   Δεν υπάρχουν συγκρούσεις μεταξύ των ενεργών mod.",
        "   Keine Konflikte zwischen den aktivierten Mods.", "   Aucun conflit entre les mods activés.", "   Aucun conflit entre les mods activés.", "   Brak konfliktów między włączonymi modami.", "   Між увімкненими модами конфліктів немає.";
    how_it_works: "HOW IT WORKS", "使用说明", "使用說明", "使い方", "사용 방법",
        "CÓMO FUNCIONA", "КАК ЭТО РАБОТАЕТ", "COMO FUNCIONA", "ΠΩΣ ΛΕΙΤΟΥΡΓΕΙ",
        "SO FUNKTIONIERT ES", "FONCTIONNEMENT", "FONCTIONNEMENT", "JAK TO DZIAŁA", "ЯК ЦЕ ПРАЦЮЄ";
    help_drop_mod: "Drop a .zip or mod folder onto this window to add it to the mods folder.", "将 .zip 或模组文件夹拖到此窗口，即可添加到模组文件夹。", "將 .zip 或模組資料夾拖到此視窗，即可加入模組資料夾。", ".zip かMODフォルダーをこのウィンドウにドロップすると、MODフォルダーに追加されます。", ".zip 또는 모드 폴더를 이 창에 끌어다 놓으면 모드 폴더에 추가됩니다.",
        "Arrastra un .zip o una carpeta de mod a esta ventana para añadirlo a la carpeta de mods.", "Перетащите в это окно .zip или папку мода, чтобы добавить его в папку модов.", "Arraste um .zip ou uma pasta de mod para esta janela para adicioná-lo à pasta de mods.", "Σύρετε ένα .zip ή φάκελο mod σε αυτό το παράθυρο για να προστεθεί στον φάκελο mod.",
        "Ziehe eine .zip oder einen Mod-Ordner auf dieses Fenster, um ihn zum Mod-Ordner hinzuzufügen.", "Glissez un .zip ou un dossier de mod sur cette fenêtre pour l'ajouter au dossier des mods.", "Glissez un .zip ou un dossier de mod sur cette fenêtre pour l'ajouter au dossier des mods.", "Upuść .zip lub folder moda na to okno, aby dodać go do folderu modów.", "Перетягніть .zip або теку мода в це вікно, щоб додати його до теки модів.";
    help_tick: "Tick a mod and press Launch to link it into the game.", "勾选模组并按“启动游戏”，即可链接到游戏中。", "勾選模組並按「啟動遊戲」，即可連結到遊戲中。", "MODにチェックを入れて「ゲーム起動」を押すと、ゲームにリンクされます。", "모드를 체크하고 '게임 실행'을 누르면 게임에 링크됩니다.",
        "Marca un mod y pulsa Iniciar para enlazarlo al juego.", "Отметьте мод и нажмите «Запустить», чтобы подключить его к игре.", "Marque um mod e clique em Iniciar para vinculá-lo ao jogo.", "Επιλέξτε ένα mod και πατήστε Εκκίνηση για να συνδεθεί στο παιχνίδι.",
        "Hake einen Mod an und klicke auf Starten, um ihn ins Spiel zu verknüpfen.", "Cochez un mod et cliquez sur Lancer pour le lier au jeu.", "Cochez un mod et cliquez sur Démarrer pour le lier au jeu.", "Zaznacz mod i naciśnij Uruchom, aby podłączyć go do gry.", "Позначте мод і натисніть «Запустити», щоб підключити його до гри.";
    help_select: "Click a row to select it, with Shift or Ctrl for more. Right-click to edit, find or delete it.", "点击一行即可选中，按住 Shift 或 Ctrl 可多选。右键可编辑、查找或删除。", "點一下列即可選取，按住 Shift 或 Ctrl 可多選。按右鍵可編輯、尋找或刪除。", "行をクリックで選択、Shift や Ctrl で複数選択できます。右クリックで編集、場所の表示、削除ができます。", "행을 클릭해 선택하고 Shift 또는 Ctrl로 여러 개를 선택하세요. 오른쪽 클릭으로 편집, 위치 열기, 삭제를 할 수 있습니다.",
        "Haz clic en una fila para seleccionarla, con Mayús o Ctrl para varias. Clic derecho para editar, localizar o eliminar.", "Щёлкните строку, чтобы выбрать её; Shift или Ctrl — для нескольких. Правый щелчок — изменить, найти или удалить.", "Clique em uma linha para selecioná-la, com Shift ou Ctrl para várias. Clique com o botão direito para editar, localizar ou excluir.", "Κάντε κλικ σε μια γραμμή για επιλογή, με Shift ή Ctrl για περισσότερες. Δεξί κλικ για επεξεργασία, εύρεση ή διαγραφή.",
        "Klicke eine Zeile an, um sie auszuwählen, mit Umschalt oder Strg für mehrere. Rechtsklick zum Bearbeiten, Suchen oder Löschen.", "Cliquez sur une ligne pour la sélectionner, avec Maj ou Ctrl pour plusieurs. Clic droit pour modifier, localiser ou supprimer.", "Cliquez sur une ligne pour la sélectionner, avec Maj ou Ctrl pour plusieurs. Clic droit pour modifier, localiser ou supprimer.", "Kliknij wiersz, aby go zaznaczyć; z Shift lub Ctrl – więcej. Prawy przycisk: edycja, lokalizacja lub usunięcie.", "Клацніть рядок, щоб вибрати його; з Shift або Ctrl — кілька. Правою кнопкою — редагувати, знайти чи видалити.";
    help_first_tick: "A mod linked for the first time must be ticked once in the game's MODS menu, then restart the game.", "首次链接的模组必须在游戏的 MODS 菜单中勾选一次，然后重启游戏。", "首次連結的模組必須在遊戲的 MODS 選單中勾選一次，然後重新啟動遊戲。", "初めてリンクしたMODは、ゲームの MODS メニューで一度チェックしてから、ゲームを再起動してください。", "처음 링크한 모드는 게임의 MODS 메뉴에서 한 번 체크한 다음 게임을 재시작해야 합니다.",
        "Un mod enlazado por primera vez debe marcarse una vez en el menú MODS del juego; después, reinicia el juego.", "Мод, подключённый впервые, нужно один раз отметить в меню MODS игры, а затем перезапустить игру.", "Um mod vinculado pela primeira vez precisa ser marcado uma vez no menu MODS do jogo; depois, reinicie o jogo.", "Ένα mod που συνδέεται πρώτη φορά πρέπει να επιλεγεί μία φορά στο μενού MODS του παιχνιδιού και μετά να γίνει επανεκκίνηση.",
        "Ein erstmals verknüpfter Mod muss einmal im MODS-Menü des Spiels angehakt werden, danach das Spiel neu starten.", "Un mod lié pour la première fois doit être coché une fois dans le menu MODS du jeu, puis le jeu redémarré.", "Un mod lié pour la première fois doit être coché une fois dans le menu MODS du jeu, puis le jeu redémarré.", "Mod podłączony po raz pierwszy trzeba raz zaznaczyć w menu MODS gry, a potem uruchomić grę ponownie.", "Мод, підключений уперше, треба один раз позначити в меню MODS гри, а потім перезапустити гру.";
    help_load_order: "Load order is set in the game's MODS menu: the mod lower in that list wins a conflict.", "加载顺序在游戏的 MODS 菜单中设置：冲突时以列表中靠下的模组为准。", "載入順序在遊戲的 MODS 選單中設定：衝突時以清單中較下方的模組為準。", "読み込み順はゲームの MODS メニューで設定します。競合した場合は一覧で下にあるMODが優先されます。", "로드 순서는 게임의 MODS 메뉴에서 설정합니다. 충돌 시 목록에서 아래에 있는 모드가 우선합니다.",
        "El orden de carga se define en el menú MODS del juego: en un conflicto gana el mod que esté más abajo.", "Порядок загрузки задаётся в меню MODS игры: при конфликте побеждает мод, стоящий ниже.", "A ordem de carregamento é definida no menu MODS do jogo: em um conflito, prevalece o mod mais abaixo na lista.", "Η σειρά φόρτωσης ορίζεται στο μενού MODS του παιχνιδιού: σε σύγκρουση υπερισχύει το mod που είναι πιο κάτω.",
        "Die Ladereihenfolge wird im MODS-Menü des Spiels festgelegt: Bei Konflikten gewinnt der weiter unten stehende Mod.", "L'ordre de chargement se règle dans le menu MODS du jeu : en cas de conflit, le mod le plus bas l'emporte.", "L'ordre de chargement se règle dans le menu MODS du jeu : en cas de conflit, le mod le plus bas l'emporte.", "Kolejność wczytywania ustawia się w menu MODS gry: przy konflikcie wygrywa mod stojący niżej.", "Порядок завантаження задається в меню MODS гри: у разі конфлікту перемагає мод, що нижче.";

    // Profiles.
    profile: "PROFILE", "配置档", "設定檔", "プロファイル", "프로필",
        "PERFIL", "ПРОФИЛЬ", "PERFIL", "ΠΡΟΦΙΛ",
        "PROFIL", "PROFIL", "PROFIL", "PROFIL", "ПРОФІЛЬ";
    profiles_unreadable: "profiles.json could not be read", "无法读取 profiles.json", "無法讀取 profiles.json", "profiles.json を読み込めませんでした", "profiles.json을 읽을 수 없습니다",
        "No se pudo leer profiles.json", "Не удалось прочитать profiles.json", "Não foi possível ler profiles.json", "Δεν ήταν δυνατή η ανάγνωση του profiles.json",
        "profiles.json konnte nicht gelesen werden", "Impossible de lire profiles.json", "Impossible de lire profiles.json", "Nie udało się odczytać profiles.json", "Не вдалося прочитати profiles.json";
    profile_hover: "Each profile keeps its own ticks. Launch applies the one shown.", "每个配置档保存各自的勾选状态。启动时应用当前显示的配置档。", "每個設定檔各自保存勾選狀態。啟動時套用目前顯示的設定檔。", "プロファイルごとにチェック状態を保存します。起動時は表示中のものが適用されます。", "각 프로필은 자체 체크 상태를 저장합니다. 실행 시 표시된 프로필이 적용됩니다.",
        "Cada perfil guarda sus propias marcas. Al Iniciar se aplica el que se muestra.", "В каждом профиле свои отметки. При запуске применяется показанный.", "Cada perfil guarda suas próprias marcações. Iniciar aplica o que está sendo exibido.", "Κάθε προφίλ κρατά τις δικές του επιλογές. Η Εκκίνηση εφαρμόζει το εμφανιζόμενο.",
        "Jedes Profil speichert eigene Haken. Beim Starten gilt das angezeigte.", "Chaque profil garde ses propres coches. Lancer applique celui qui est affiché.", "Chaque profil garde ses propres coches. Démarrer applique celui qui est affiché.", "Każdy profil ma własne zaznaczenia. Uruchom stosuje wyświetlany.", "Кожен профіль має власні позначки. Під час запуску застосовується показаний.";
    new: "New…", "新建…", "新增…", "新規…", "새로 만들기…",
        "Nuevo…", "Новый…", "Novo…", "Νέο…",
        "Neu…", "Nouveau…", "Nouveau…", "Nowy…", "Новий…";
    new_hover: "A new profile with the same ticks as this one", "新建一个与当前勾选状态相同的配置档", "新增一個與目前勾選狀態相同的設定檔", "現在と同じチェック状態の新しいプロファイルを作ります", "현재와 같은 체크 상태의 새 프로필",
        "Un perfil nuevo con las mismas marcas que este", "Новый профиль с теми же отметками, что и в этом", "Um novo perfil com as mesmas marcações deste", "Νέο προφίλ με τις ίδιες επιλογές με αυτό",
        "Ein neues Profil mit denselben Haken wie dieses", "Un nouveau profil avec les mêmes coches que celui-ci", "Un nouveau profil avec les mêmes coches que celui-ci", "Nowy profil z takimi samymi zaznaczeniami jak ten", "Новий профіль із такими самими позначками";
    rename_more: "Rename…", "重命名…", "重新命名…", "名前を変更…", "이름 바꾸기…",
        "Renombrar…", "Переименовать…", "Renomear…", "Μετονομασία…",
        "Umbenennen…", "Renommer…", "Renommer…", "Zmień nazwę…", "Перейменувати…";
    delete_more: "Delete…", "删除…", "刪除…", "削除…", "삭제…",
        "Eliminar…", "Удалить…", "Excluir…", "Διαγραφή…",
        "Löschen…", "Supprimer…", "Supprimer…", "Usuń…", "Видалити…";
    delete_profile_hover: "Delete this profile. The mods are kept.", "删除此配置档。模组会保留。", "刪除此設定檔。模組會保留。", "このプロファイルを削除します。MODは残ります。", "이 프로필을 삭제합니다. 모드는 유지됩니다.",
        "Eliminar este perfil. Los mods se conservan.", "Удалить этот профиль. Моды останутся.", "Excluir este perfil. Os mods são mantidos.", "Διαγραφή αυτού του προφίλ. Τα mod διατηρούνται.",
        "Dieses Profil löschen. Die Mods bleiben erhalten.", "Supprimer ce profil. Les mods sont conservés.", "Supprimer ce profil. Les mods sont conservés.", "Usuń ten profil. Mody zostaną.", "Видалити цей профіль. Моди залишаться.";
    only_profile: "The only profile can't be deleted", "唯一的配置档无法删除", "唯一的設定檔無法刪除", "最後のプロファイルは削除できません", "유일한 프로필은 삭제할 수 없습니다",
        "No se puede eliminar el único perfil", "Единственный профиль нельзя удалить", "O único perfil não pode ser excluído", "Το μοναδικό προφίλ δεν μπορεί να διαγραφεί",
        "Das einzige Profil kann nicht gelöscht werden", "Le seul profil ne peut pas être supprimé", "Le seul profil ne peut pas être supprimé", "Nie można usunąć jedynego profilu", "Єдиний профіль не можна видалити";
    new_profile: "New profile", "新建配置档", "新增設定檔", "新しいプロファイル", "새 프로필",
        "Perfil nuevo", "Новый профиль", "Novo perfil", "Νέο προφίλ",
        "Neues Profil", "Nouveau profil", "Nouveau profil", "Nowy profil", "Новий профіль";
    create: "Create", "创建", "建立", "作成", "만들기",
        "Crear", "Создать", "Criar", "Δημιουργία",
        "Erstellen", "Créer", "Créer", "Utwórz", "Створити";
    rename: "Rename", "重命名", "重新命名", "名前を変更", "이름 바꾸기",
        "Renombrar", "Переименовать", "Renomear", "Μετονομασία",
        "Umbenennen", "Renommer", "Renommer", "Zmień nazwę", "Перейменувати";
    ticks_lost: "Its ticks are lost. The mods are kept.", "它的勾选状态会丢失。模组会保留。", "它的勾選狀態會遺失。模組會保留。", "チェック状態は失われます。MODは残ります。", "체크 상태가 사라집니다. 모드는 유지됩니다.",
        "Sus marcas se pierden. Los mods se conservan.", "Его отметки будут потеряны. Моды останутся.", "As marcações serão perdidas. Os mods são mantidos.", "Οι επιλογές του χάνονται. Τα mod διατηρούνται.",
        "Seine Haken gehen verloren. Die Mods bleiben erhalten.", "Ses coches seront perdues. Les mods sont conservés.", "Ses coches seront perdues. Les mods sont conservés.", "Jego zaznaczenia przepadną. Mody zostaną.", "Його позначки буде втрачено. Моди залишаться.";
    profile_name: "Profile name", "配置档名称", "設定檔名稱", "プロファイル名", "프로필 이름",
        "Nombre del perfil", "Имя профиля", "Nome do perfil", "Όνομα προφίλ",
        "Profilname", "Nom du profil", "Nom du profil", "Nazwa profilu", "Назва профілю";
    type_a_name: "Type a name.", "请输入名称。", "請輸入名稱。", "名前を入力してください。", "이름을 입력하세요.",
        "Escribe un nombre.", "Введите имя.", "Digite um nome.", "Πληκτρολογήστε ένα όνομα.",
        "Gib einen Namen ein.", "Saisissez un nom.", "Saisissez un nom.", "Wpisz nazwę.", "Введіть назву.";
    name_too_long: "That name is too long.", "名称太长。", "名稱太長。", "名前が長すぎます。", "이름이 너무 깁니다.",
        "Ese nombre es demasiado largo.", "Слишком длинное имя.", "Esse nome é longo demais.", "Το όνομα είναι πολύ μεγάλο.",
        "Dieser Name ist zu lang.", "Ce nom est trop long.", "Ce nom est trop long.", "Ta nazwa jest za długa.", "Назва задовга.";
    name_taken: "There is already a profile with that name.", "已存在同名的配置档。", "已有同名的設定檔。", "同じ名前のプロファイルがあります。", "같은 이름의 프로필이 이미 있습니다.",
        "Ya existe un perfil con ese nombre.", "Профиль с таким именем уже есть.", "Já existe um perfil com esse nome.", "Υπάρχει ήδη προφίλ με αυτό το όνομα.",
        "Es gibt bereits ein Profil mit diesem Namen.", "Un profil porte déjà ce nom.", "Un profil porte déjà ce nom.", "Profil o tej nazwie już istnieje.", "Профіль із такою назвою вже є.";

    // User files: translations (.po) and music (.mp3, .ogg, .wav).
    panel_translations: "TRANSLATIONS", "翻译", "翻譯", "翻訳", "번역",
        "TRADUCCIONES", "ПЕРЕВОДЫ", "TRADUÇÕES", "ΜΕΤΑΦΡΑΣΕΙΣ",
        "ÜBERSETZUNGEN", "TRADUCTIONS", "TRADUCTIONS", "TŁUMACZENIA", "ПЕРЕКЛАДИ";
    panel_music: "MUSIC", "音乐", "音樂", "音楽", "음악",
        "MÚSICA", "МУЗЫКА", "MÚSICA", "ΜΟΥΣΙΚΗ",
        "MUSIK", "MUSIQUE", "MUSIQUE", "MUZYKA", "МУЗИКА";
    panel_decals: "DECALS", "贴花", "貼花", "デカール", "데칼", "CALCOMANÍAS", "ДЕКАЛИ", "DECALQUES", "ΧΑΛΚΟΜΑΝΙΕΣ", "DECALS", "DÉCALCOMANIES", "DÉCALQUES", "KALKOMANIE", "ДЕКАЛІ";
    drop_translation: "Drop a .po translation, or a .zip with translations, onto this window to add it.", "将 .po 翻译文件或含有翻译的 .zip 拖到此窗口即可添加。", "將 .po 翻譯檔或含有翻譯的 .zip 拖到此視窗即可新增。", ".po 翻訳ファイルか、翻訳の入った .zip をこのウィンドウにドロップすると追加できます。", ".po 번역 파일이나 번역이 든 .zip을 이 창에 끌어다 놓으면 추가됩니다.",
        "Arrastra una traducción .po, o un .zip con traducciones, a esta ventana para añadirla.", "Перетащите в это окно перевод .po или .zip с переводами, чтобы добавить.", "Arraste uma tradução .po, ou um .zip com traduções, para esta janela para adicioná-la.", "Σύρετε μια μετάφραση .po ή ένα .zip με μεταφράσεις σε αυτό το παράθυρο για προσθήκη.",
        "Ziehe eine .po-Übersetzung oder eine .zip mit Übersetzungen auf dieses Fenster, um sie hinzuzufügen.", "Glissez une traduction .po, ou un .zip de traductions, sur cette fenêtre pour l'ajouter.", "Glissez une traduction .po, ou un .zip de traductions, sur cette fenêtre pour l'ajouter.", "Upuść tłumaczenie .po lub plik .zip z tłumaczeniami na to okno, aby je dodać.", "Перетягніть переклад .po або .zip із перекладами в це вікно, щоб додати.";
    no_translation_match: "No translations match the filter.", "没有符合筛选条件的翻译。", "沒有符合篩選條件的翻譯。", "条件に合う翻訳はありません。", "필터와 일치하는 번역이 없습니다.",
        "Ninguna traducción coincide con el filtro.", "Нет переводов, подходящих под фильтр.", "Nenhuma tradução corresponde ao filtro.", "Καμία μετάφραση δεν ταιριάζει με το φίλτρο.",
        "Keine Übersetzungen passen zum Filter.", "Aucune traduction ne correspond au filtre.", "Aucune traduction ne correspond au filtre.", "Żadne tłumaczenie nie pasuje do filtra.", "Жоден переклад не відповідає фільтру.";
    get_translations: "Get translations", "获取翻译", "取得翻譯", "翻訳を入手", "번역 받기",
        "Obtener traducciones", "Получить переводы", "Obter traduções", "Εύρεση μεταφράσεων",
        "Übersetzungen holen", "Obtenir des traductions", "Obtenir des traductions", "Znajdź tłumaczenia", "Отримати переклади";
    download_translations: "Download translations", "下载翻译", "下載翻譯", "翻訳をダウンロード", "번역 내려받기",
        "Descargar traducciones", "Скачать переводы", "Baixar traduções", "Λήψη μεταφράσεων",
        "Übersetzungen herunterladen", "Télécharger des traductions", "Télécharger des traductions", "Pobierz tłumaczenia", "Завантажити переклади";
    download_translations_note: "Get the latest files from GitHub", "从 GitHub 获取最新文件", "從 GitHub 取得最新檔案", "GitHub から最新のファイルを入手します", "GitHub에서 최신 파일을 받습니다",
        "Obtén los archivos más recientes en GitHub", "Последние файлы с GitHub", "Obtenha os arquivos mais recentes no GitHub", "Τα πιο πρόσφατα αρχεία από το GitHub",
        "Hol dir die neuesten Dateien von GitHub", "Obtenez les derniers fichiers sur GitHub", "Obtenez les derniers fichiers sur GitHub", "Najnowsze pliki z GitHuba", "Найновіші файли з GitHub";
    request_language: "Request a language", "请求添加语言", "請求新增語言", "言語をリクエスト", "언어 요청",
        "Solicitar un idioma", "Запросить язык", "Solicitar um idioma", "Αίτημα για γλώσσα",
        "Sprache anfragen", "Demander une langue", "Demander une langue", "Poproś o język", "Запит на нову мову";
    request_language_note: "Ask for one that is missing", "申请目前缺少的语言", "申請目前缺少的語言", "まだない言語を依頼します", "아직 없는 언어를 요청합니다",
        "Pide uno que falte", "Попросите язык, которого ещё нет", "Peça um que esteja faltando", "Ζητήστε μία που λείπει",
        "Bitte um eine, die noch fehlt", "Demandez-en une qui manque", "Demandez-en une qui manque", "Poproś o taki, którego brakuje", "Попросіть мову, якої бракує";
    play_in: "Play in", "播放场合", "播放場合", "再生する場所", "재생 위치",
        "Sonar en", "Где играть", "Tocar em", "Αναπαραγωγή σε",
        "Abspielen in", "Jouer dans", "Jouer dans", "Odtwarzaj w", "Грати в";
    play_in_old_game: "Needs game version 0.7.10 or newer.", "需要游戏版本 0.7.10 或更新版本。", "需要遊戲版本 0.7.10 或更新版本。", "ゲームバージョン 0.7.10 以降が必要です。", "게임 버전 0.7.10 이상이 필요합니다.",
        "Requiere la versión 0.7.10 del juego o posterior.", "Требуется версия игры 0.7.10 или новее.", "Requer a versão 0.7.10 do jogo ou mais recente.", "Απαιτεί έκδοση παιχνιδιού 0.7.10 ή νεότερη.",
        "Benötigt Spielversion 0.7.10 oder neuer.", "Nécessite la version 0.7.10 du jeu ou plus récente.", "Nécessite la version 0.7.10 du jeu ou plus récente.", "Wymaga gry w wersji 0.7.10 lub nowszej.", "Потрібна версія гри 0.7.10 або новіша.";
    place_anywhere: "Anywhere", "任何场合", "任何場合", "どこでも", "어디서나",
        "En cualquier parte", "Везде", "Em qualquer lugar", "Παντού",
        "Überall", "Partout", "Partout", "Wszędzie", "Скрізь";
    place_menu: "Title screen", "标题画面", "標題畫面", "タイトル画面", "타이틀 화면",
        "Pantalla de título", "Главный экран", "Tela de título", "Οθόνη τίτλου",
        "Titelbildschirm", "Écran titre", "Écran titre", "Ekran tytułowy", "Головний екран";
    place_base: "Base", "基地", "基地", "基地", "기지",
        "Base", "База", "Base", "Βάση",
        "Basis", "Base", "Base", "Baza", "База";
    place_combat: "Sorties", "出击", "出擊", "出撃中", "출격",
        "Salidas", "Вылеты", "Missões", "Αποστολές",
        "Einsätze", "Sorties", "Sorties", "Wyloty", "Вильоти";
    drop_music: "Drop an .ogg, .wav or .mp3 song onto this window to add it.", "将 .ogg、.wav 或 .mp3 歌曲拖到此窗口即可添加。", "將 .ogg、.wav 或 .mp3 歌曲拖到此視窗即可新增。", ".ogg、.wav、.mp3 の曲をこのウィンドウにドロップすると追加できます。", ".ogg, .wav 또는 .mp3 노래를 이 창에 끌어다 놓으면 추가됩니다.",
        "Arrastra una canción .ogg, .wav o .mp3 a esta ventana para añadirla.", "Перетащите в это окно песню .ogg, .wav или .mp3, чтобы добавить её.", "Arraste uma música .ogg, .wav ou .mp3 para esta janela para adicioná-la.", "Σύρετε ένα τραγούδι .ogg, .wav ή .mp3 σε αυτό το παράθυρο για προσθήκη.",
        "Ziehe einen .ogg-, .wav- oder .mp3-Song auf dieses Fenster, um ihn hinzuzufügen.", "Glissez un morceau .ogg, .wav ou .mp3 sur cette fenêtre pour l'ajouter.", "Glissez un morceau .ogg, .wav ou .mp3 sur cette fenêtre pour l'ajouter.", "Upuść utwór .ogg, .wav lub .mp3 na to okno, aby go dodać.", "Перетягніть пісню .ogg, .wav або .mp3 у це вікно, щоб додати її.";
    drop_decal: "Drop a .png or .jpg picture onto this window to add it.", "将 .png 或 .jpg 图片拖到此窗口即可添加。", "將 .png 或 .jpg 圖片拖到此視窗即可新增。", ".png か .jpg の画像をこのウィンドウにドロップすると追加できます。", ".png 또는 .jpg 그림을 이 창에 끌어다 놓으면 추가됩니다.", "Arrastra una imagen .png o .jpg a esta ventana para añadirla.", "Перетащите в это окно картинку .png или .jpg, чтобы добавить её.", "Arraste uma imagem .png ou .jpg para esta janela para adicioná-la.", "Σύρετε μια εικόνα .png ή .jpg σε αυτό το παράθυρο για προσθήκη.", "Ziehe ein .png- oder .jpg-Bild auf dieses Fenster, um es hinzuzufügen.", "Glissez une image .png ou .jpg sur cette fenêtre pour l'ajouter.", "Glissez une image .png ou .jpg sur cette fenêtre pour l'ajouter.", "Upuść obraz .png lub .jpg na to okno, aby go dodać.", "Перетягніть зображення .png або .jpg у це вікно, щоб додати його.";
    no_music_match: "No music matches the filter.", "没有符合筛选条件的音乐。", "沒有符合篩選條件的音樂。", "条件に合う音楽はありません。", "필터와 일치하는 음악이 없습니다.",
        "Ninguna canción coincide con el filtro.", "Нет музыки, подходящей под фильтр.", "Nenhuma música corresponde ao filtro.", "Καμία μουσική δεν ταιριάζει με το φίλτρο.",
        "Keine Musik passt zum Filter.", "Aucune musique ne correspond au filtre.", "Aucune musique ne correspond au filtre.", "Żadna muzyka nie pasuje do filtra.", "Жодна музика не відповідає фільтру.";
    no_decal_match: "No decals match the filter.", "没有符合筛选条件的贴花。", "沒有符合篩選條件的貼花。", "条件に合うデカールはありません。", "필터와 일치하는 데칼이 없습니다.", "Ninguna calcomanía coincide con el filtro.", "Нет декалей, подходящих под фильтр.", "Nenhum decalque corresponde ao filtro.", "Καμία χαλκομανία δεν ταιριάζει με το φίλτρο.", "Keine Decals passen zum Filter.", "Aucune décalcomanie ne correspond au filtre.", "Aucun décalque ne correspond au filtre.", "Żadna kalkomania nie pasuje do filtra.", "Жодна декаль не відповідає фільтру.";
    col_language: "LANGUAGE", "语言", "語言", "言語", "언어",
        "IDIOMA", "ЯЗЫК", "IDIOMA", "ΓΛΩΣΣΑ",
        "SPRACHE", "LANGUE", "LANGUE", "JĘZYK", "МОВА";
    file_off: "Not in the game. Tick the box to add it.", "不在游戏中。勾选即可添加。", "不在遊戲中。勾選即可新增。", "ゲームに入っていません。チェックすると追加します。", "게임에 없습니다. 체크하면 추가됩니다.",
        "No está en el juego. Marca la casilla para añadirlo.", "Не в игре. Поставьте галочку, чтобы добавить.", "Não está no jogo. Marque a caixa para adicionar.", "Δεν είναι στο παιχνίδι. Επιλέξτε το πλαίσιο για προσθήκη.",
        "Nicht im Spiel. Kästchen anhaken, um es hinzuzufügen.", "Pas dans le jeu. Cochez la case pour l'ajouter.", "Pas dans le jeu. Cochez la case pour l'ajouter.", "Nie ma w grze. Zaznacz pole, aby dodać.", "Немає в грі. Позначте, щоб додати.";
    file_linked: "In the game. Untick the box to take it out.", "已在游戏中。取消勾选即可移出。", "已在遊戲中。取消勾選即可移出。", "ゲームに入っています。チェックを外すと取り除きます。", "게임에 있습니다. 체크를 해제하면 제거됩니다.",
        "Está en el juego. Desmarca la casilla para quitarlo.", "В игре. Снимите галочку, чтобы убрать.", "Está no jogo. Desmarque a caixa para retirar.", "Είναι στο παιχνίδι. Αποεπιλέξτε το πλαίσιο για αφαίρεση.",
        "Im Spiel. Haken entfernen, um es herauszunehmen.", "Dans le jeu. Décochez la case pour le retirer.", "Dans le jeu. Décochez la case pour le retirer.", "Jest w grze. Odznacz pole, aby usunąć.", "Є в грі. Зніміть позначку, щоб прибрати.";
    file_in_game: "Put in the game's user-dropbox folder by hand. Unticking moves it into your User Dropbox folder.", "手动放入游戏 user-dropbox 文件夹的文件。取消勾选会将其移到你的 User Dropbox 文件夹。", "手動放入遊戲 user-dropbox 資料夾的檔案。取消勾選會將其移到你的 User Dropbox 資料夾。", "ゲームの user-dropbox フォルダーに手動で入れたファイルです。チェックを外すと User Dropbox フォルダーに移します。", "게임의 user-dropbox 폴더에 직접 넣은 파일입니다. 체크를 해제하면 User Dropbox 폴더로 이동합니다.",
        "Puesto a mano en la carpeta user-dropbox del juego. Al desmarcarlo pasa a tu carpeta User Dropbox.", "Положен вручную в папку user-dropbox игры. При снятии отметки переместится в вашу папку User Dropbox.", "Colocado manualmente na pasta user-dropbox do jogo. Ao desmarcar, vai para a sua pasta User Dropbox.", "Τοποθετήθηκε χειροκίνητα στον φάκελο user-dropbox του παιχνιδιού. Η αποεπιλογή το μεταφέρει στον φάκελο User Dropbox σας.",
        "Von Hand in den Ordner user-dropbox des Spiels gelegt. Ohne Haken wandert es in deinen User-Dropbox-Ordner.", "Placé à la main dans le dossier user-dropbox du jeu. Le décocher le déplace dans votre dossier User Dropbox.", "Placé à la main dans le dossier user-dropbox du jeu. Le décocher le déplace dans votre dossier User Dropbox.", "Włożony ręcznie do folderu user-dropbox gry. Odznaczenie przenosi go do twojego folderu User Dropbox.", "Покладено вручну в теку user-dropbox гри. Зняття позначки переносить його у вашу теку User Dropbox.";
    help_drop_translation: "Drop a .po, or a .zip with .po files, onto this window to add it. A file of the same name replaces the old one.", "将 .po 或含有 .po 的 .zip 拖到此窗口即可添加。同名文件会替换旧文件。", "將 .po 或含有 .po 的 .zip 拖到此視窗即可新增。同名檔案會取代舊檔案。", ".po か、.po の入った .zip をこのウィンドウにドロップすると追加されます。同じ名前のファイルは置き換えられます。", ".po 파일이나 .po 파일이 든 .zip을 이 창에 끌어다 놓으면 추가됩니다. 같은 이름의 파일은 기존 파일을 대체합니다.",
        "Arrastra un .po, o un .zip con archivos .po, a esta ventana para añadirlo. Un archivo con el mismo nombre sustituye al anterior.", "Перетащите в это окно .po или .zip с файлами .po, чтобы добавить. Файл с тем же именем заменит старый.", "Arraste um .po, ou um .zip com arquivos .po, para esta janela para adicioná-lo. Um arquivo com o mesmo nome substitui o antigo.", "Σύρετε ένα .po ή ένα .zip με αρχεία .po σε αυτό το παράθυρο για προσθήκη. Αρχείο με το ίδιο όνομα αντικαθιστά το παλιό.",
        "Ziehe eine .po oder eine .zip mit .po-Dateien auf dieses Fenster, um sie hinzuzufügen. Eine gleichnamige Datei ersetzt die alte.", "Glissez un .po, ou un .zip de fichiers .po, sur cette fenêtre pour l'ajouter. Un fichier du même nom remplace l'ancien.", "Glissez un .po, ou un .zip de fichiers .po, sur cette fenêtre pour l'ajouter. Un fichier du même nom remplace l'ancien.", "Upuść .po lub plik .zip z plikami .po na to okno, aby dodać. Plik o tej samej nazwie zastępuje stary.", "Перетягніть .po або .zip із файлами .po в це вікно, щоб додати. Файл із такою самою назвою замінить старий.";
    help_tick_translation: "A tick takes effect at once, with the game closed.", "勾选在游戏关闭时立即生效。", "勾選在遊戲關閉時立即生效。", "チェックはゲームを閉じていればすぐに反映されます。", "게임이 닫혀 있으면 체크가 즉시 적용됩니다.",
        "Una marca surte efecto al momento, con el juego cerrado.", "Отметка действует сразу, если игра закрыта.", "A marcação vale na hora, com o jogo fechado.", "Η επιλογή ισχύει αμέσως, με το παιχνίδι κλειστό.",
        "Ein Haken wirkt sofort, wenn das Spiel geschlossen ist.", "Une coche prend effet immédiatement, jeu fermé.", "Une coche prend effet immédiatement, jeu fermé.", "Zaznaczenie działa od razu, gdy gra jest zamknięta.", "Позначка діє одразу, якщо гру закрито.";
    help_pick_language: "Then pick the language in the game, under SETTINGS > GAMEPLAY > LANGUAGE.", "然后在游戏的 SETTINGS > GAMEPLAY > LANGUAGE 中选择语言。", "然後在遊戲的 SETTINGS > GAMEPLAY > LANGUAGE 中選擇語言。", "その後、ゲームの SETTINGS > GAMEPLAY > LANGUAGE で言語を選びます。", "그다음 게임의 SETTINGS > GAMEPLAY > LANGUAGE에서 언어를 선택하세요.",
        "Después elige el idioma en el juego, en SETTINGS > GAMEPLAY > LANGUAGE.", "Затем выберите язык в игре: SETTINGS > GAMEPLAY > LANGUAGE.", "Depois escolha o idioma no jogo, em SETTINGS > GAMEPLAY > LANGUAGE.", "Έπειτα επιλέξτε τη γλώσσα στο παιχνίδι, στο SETTINGS > GAMEPLAY > LANGUAGE.",
        "Wähle dann die Sprache im Spiel unter SETTINGS > GAMEPLAY > LANGUAGE.", "Choisissez ensuite la langue dans le jeu, sous SETTINGS > GAMEPLAY > LANGUAGE.", "Choisissez ensuite la langue dans le jeu, sous SETTINGS > GAMEPLAY > LANGUAGE.", "Potem wybierz język w grze: SETTINGS > GAMEPLAY > LANGUAGE.", "Потім виберіть мову в грі: SETTINGS > GAMEPLAY > LANGUAGE.";
    help_pick_decal: "Then place it on your TSF in the game's hangar, on the DECALS tab.", "然后在游戏机库的 DECALS 标签页中贴到你的 TSF 上。", "然後在遊戲機庫的 DECALS 分頁中貼到你的 TSF 上。", "その後、ゲームの格納庫の DECALS タブで TSF に貼ります。", "그다음 게임 격납고의 DECALS 탭에서 TSF에 붙이세요.", "Después colócala en tu TSF en el hangar del juego, en la pestaña DECALS.", "Затем разместите декаль на своём TSF в ангаре игры, на вкладке DECALS.", "Depois aplique no seu TSF no hangar do jogo, na aba DECALS.", "Έπειτα τοποθετήστε τη στο TSF σας στο υπόστεγο του παιχνιδιού, στην καρτέλα DECALS.", "Setze das Decal dann im Hangar des Spiels im Reiter DECALS auf deinen TSF.", "Placez-la ensuite sur votre TSF dans le hangar du jeu, sous l'onglet DECALS.", "Placez-le ensuite sur votre TSF dans le hangar du jeu, sous l'onglet DECALS.", "Potem umieść ją na swoim TSF w hangarze gry, na karcie DECALS.", "Потім розмістіть декаль на своєму TSF в ангарі гри, на вкладці DECALS.";
    help_drop_music: "Drop an .ogg, .wav or .mp3 onto this window to add it. New music switches on by default.", "将 .ogg、.wav 或 .mp3 拖到此窗口即可添加。新添加的音乐默认启用。", "將 .ogg、.wav 或 .mp3 拖到此視窗即可新增。新增的音樂預設啟用。", ".ogg、.wav、.mp3 をこのウィンドウにドロップすると追加されます。追加した音楽は既定で有効になります。", ".ogg, .wav 또는 .mp3를 이 창에 끌어다 놓으면 추가됩니다. 새 음악은 기본적으로 켜집니다.",
        "Arrastra un .ogg, .wav o .mp3 a esta ventana para añadirlo. La música nueva se activa por defecto.", "Перетащите в это окно .ogg, .wav или .mp3, чтобы добавить. Новая музыка включается сразу.", "Arraste um .ogg, .wav ou .mp3 para esta janela para adicioná-lo. Músicas novas já vêm ativadas.", "Σύρετε ένα .ogg, .wav ή .mp3 σε αυτό το παράθυρο για προσθήκη. Η νέα μουσική ενεργοποιείται από προεπιλογή.",
        "Ziehe eine .ogg, .wav oder .mp3 auf dieses Fenster. Neue Musik ist standardmäßig aktiv.", "Glissez un .ogg, .wav ou .mp3 sur cette fenêtre pour l'ajouter. La nouvelle musique est activée par défaut.", "Glissez un .ogg, .wav ou .mp3 sur cette fenêtre pour l'ajouter. La nouvelle musique est activée par défaut.", "Upuść .ogg, .wav lub .mp3 na to okno, aby dodać. Nowa muzyka jest domyślnie włączona.", "Перетягніть .ogg, .wav або .mp3 у це вікно, щоб додати. Нова музика вмикається автоматично.";
    help_drop_decal: "Drop a .png or .jpg onto this window to add it. New decals switch on by default.", "将 .png 或 .jpg 拖到此窗口即可添加。新添加的贴花默认启用。", "將 .png 或 .jpg 拖到此視窗即可新增。新增的貼花預設啟用。", ".png や .jpg をこのウィンドウにドロップすると追加されます。追加したデカールは既定で有効になります。", ".png 또는 .jpg를 이 창에 끌어다 놓으면 추가됩니다. 새 데칼은 기본적으로 켜집니다.", "Arrastra un .png o .jpg a esta ventana para añadirlo. Las calcomanías nuevas se activan por defecto.", "Перетащите в это окно .png или .jpg, чтобы добавить. Новые декали включаются сразу.", "Arraste um .png ou .jpg para esta janela para adicioná-lo. Decalques novos já vêm ativados.", "Σύρετε ένα .png ή .jpg σε αυτό το παράθυρο για προσθήκη. Οι νέες χαλκομανίες ενεργοποιούνται από προεπιλογή.", "Ziehe eine .png oder .jpg auf dieses Fenster. Neue Decals sind standardmäßig aktiv.", "Glissez un .png ou .jpg sur cette fenêtre pour l'ajouter. Les nouvelles décalcomanies sont activées par défaut.", "Glissez un .png ou .jpg sur cette fenêtre pour l'ajouter. Les nouveaux décalques sont activés par défaut.", "Upuść .png lub .jpg na to okno, aby dodać. Nowe kalkomanie są domyślnie włączone.", "Перетягніть .png або .jpg у це вікно, щоб додати. Нові декалі вмикаються автоматично.";
    help_replace_music: "A tick takes effect at once, with the game closed. A file of the same name replaces the old one.", "勾选在游戏关闭时立即生效。同名文件会替换旧文件。", "勾選在遊戲關閉時立即生效。同名檔案會取代舊檔案。", "チェックはゲームを閉じていればすぐに反映されます。同じ名前のファイルは置き換えられます。", "게임이 닫혀 있으면 체크가 즉시 적용됩니다. 같은 이름의 파일은 기존 파일을 대체합니다.",
        "Una marca surte efecto al momento, con el juego cerrado. Un archivo con el mismo nombre sustituye al anterior.", "Отметка действует сразу, если игра закрыта. Файл с тем же именем заменит старый.", "A marcação vale na hora, com o jogo fechado. Um arquivo com o mesmo nome substitui o antigo.", "Η επιλογή ισχύει αμέσως, με το παιχνίδι κλειστό. Αρχείο με το ίδιο όνομα αντικαθιστά το παλιό.",
        "Ein Haken wirkt sofort, wenn das Spiel geschlossen ist. Eine gleichnamige Datei ersetzt die alte.", "Une coche prend effet immédiatement, jeu fermé. Un fichier du même nom remplace l'ancien.", "Une coche prend effet immédiatement, jeu fermé. Un fichier du même nom remplace l'ancien.", "Zaznaczenie działa od razu, gdy gra jest zamknięta. Plik o tej samej nazwie zastępuje stary.", "Позначка діє одразу, якщо гру закрито. Файл із такою самою назвою замінить старий.";
    help_place_music: "Right-click a song to have it play only on the title screen, at the base or in sorties.", "右键点击歌曲，可设为只在标题画面、基地或出击时播放。", "在歌曲上按右鍵，可設為只在標題畫面、基地或出擊時播放。", "曲を右クリックすると、タイトル画面、基地、出撃中のいずれかだけで再生するように設定できます。", "노래를 마우스 오른쪽 버튼으로 클릭하면 타이틀 화면, 기지 또는 출격 중에만 재생되도록 설정할 수 있습니다.",
        "Haz clic derecho en una canción para que suene solo en la pantalla de título, en la base o en las salidas.", "Щёлкните песню правой кнопкой, чтобы она играла только на главном экране, на базе или в вылетах.", "Clique com o botão direito em uma música para tocá-la só na tela de título, na base ou nas missões.", "Κάντε δεξί κλικ σε ένα τραγούδι για να παίζει μόνο στην οθόνη τίτλου, στη βάση ή στις αποστολές.",
        "Klicke einen Song mit rechts an, damit er nur auf dem Titelbildschirm, in der Basis oder im Einsatz läuft.", "Faites un clic droit sur un morceau pour le jouer seulement à l'écran titre, à la base ou en sortie.", "Faites un clic droit sur un morceau pour le jouer seulement à l'écran titre, à la base ou en sortie.", "Kliknij utwór prawym przyciskiem, by grał tylko na ekranie tytułowym, w bazie lub podczas wylotów.", "Клацніть пісню правою кнопкою, щоб вона грала лише на головному екрані, на базі або у вильотах.";
    help_play_music: "Then press , in the game until it says MY MUSIC; . plays the next song.", "然后在游戏中按 , 直到显示 MY MUSIC；按 . 播放下一首。", "然後在遊戲中按 , 直到顯示 MY MUSIC；按 . 播放下一首。", "その後、ゲーム内で , を押して MY MUSIC に切り替えます。. で次の曲へ。", "그다음 게임에서 , 를 눌러 MY MUSIC이 나올 때까지 전환하세요. . 로 다음 곡을 재생합니다.",
        "Luego pulsa , en el juego hasta que diga MY MUSIC; . pasa a la siguiente canción.", "Затем в игре нажимайте , пока не появится MY MUSIC; . — следующая песня.", "Depois pressione , no jogo até aparecer MY MUSIC; . toca a próxima música.", "Έπειτα πατήστε , στο παιχνίδι μέχρι να γράψει MY MUSIC· το . παίζει το επόμενο τραγούδι.",
        "Drücke dann im Spiel , bis MY MUSIC erscheint; . spielt den nächsten Song.", "Appuyez ensuite sur , dans le jeu jusqu'à voir MY MUSIC ; . passe au morceau suivant.", "Appuyez ensuite sur , dans le jeu jusqu'à voir MY MUSIC; . passe au morceau suivant.", "Potem naciskaj , w grze, aż pojawi się MY MUSIC; . odtwarza następny utwór.", "Потім у грі натискайте , доки не з'явиться MY MUSIC; . — наступна пісня.";
    dropbox_folder: "USER DROPBOX FOLDER", "User Dropbox 文件夹", "User Dropbox 資料夾", "User Dropbox フォルダー", "User Dropbox 폴더",
        "CARPETA USER DROPBOX", "ПАПКА USER DROPBOX", "PASTA USER DROPBOX", "ΦΑΚΕΛΟΣ USER DROPBOX",
        "USER-DROPBOX-ORDNER", "DOSSIER USER DROPBOX", "DOSSIER USER DROPBOX", "FOLDER USER DROPBOX", "ТЕКА USER DROPBOX";
    dropbox_folder_hover: "Choose the folder your translations and music are in", "选择存放翻译和音乐的文件夹", "選擇存放翻譯和音樂的資料夾", "翻訳と音楽があるフォルダーを選びます", "번역과 음악이 있는 폴더를 선택합니다",
        "Elige la carpeta donde están tus traducciones y música", "Выберите папку с вашими переводами и музыкой", "Escolha a pasta onde estão suas traduções e músicas", "Επιλέξτε τον φάκελο με τις μεταφράσεις και τη μουσική σας",
        "Wähle den Ordner mit deinen Übersetzungen und deiner Musik", "Choisissez le dossier contenant vos traductions et votre musique", "Choisissez le dossier contenant vos traductions et votre musique", "Wybierz folder z twoimi tłumaczeniami i muzyką", "Виберіть теку з вашими перекладами й музикою";
    default_dropbox_hover: "Use the user_dropbox folder beside the manager", "使用管理器旁边的 user_dropbox 文件夹", "使用管理器旁邊的 user_dropbox 資料夾", "マネージャーと同じ場所の user_dropbox フォルダーを使います", "매니저 옆의 user_dropbox 폴더를 사용합니다",
        "Usar la carpeta user_dropbox junto al gestor", "Использовать папку user_dropbox рядом с менеджером", "Usar a pasta user_dropbox ao lado do gerenciador", "Χρήση του φακέλου user_dropbox δίπλα στον διαχειριστή",
        "Den Ordner user_dropbox neben dem Manager verwenden", "Utiliser le dossier user_dropbox à côté du gestionnaire", "Utiliser le dossier user_dropbox à côté du gestionnaire", "Użyj folderu user_dropbox obok menedżera", "Використовувати теку user_dropbox поруч із менеджером";
    choose_dropbox_dialog: "Choose the folder your translations and music are in", "选择存放翻译和音乐的文件夹", "選擇存放翻譯和音樂的資料夾", "翻訳と音楽があるフォルダーを選択", "번역과 음악이 있는 폴더 선택",
        "Elige la carpeta donde están tus traducciones y música", "Выберите папку с вашими переводами и музыкой", "Escolha a pasta onde estão suas traduções e músicas", "Επιλέξτε τον φάκελο με τις μεταφράσεις και τη μουσική σας",
        "Wähle den Ordner mit deinen Übersetzungen und deiner Musik", "Choisissez le dossier contenant vos traductions et votre musique", "Choisissez le dossier contenant vos traductions et votre musique", "Wybierz folder z twoimi tłumaczeniami i muzyką", "Виберіть теку з вашими перекладами й музикою";
    close_before_user_files: "Close the game before switching translations or music.", "切换翻译或音乐前请先关闭游戏。", "切換翻譯或音樂前請先關閉遊戲。", "翻訳や音楽を切り替える前にゲームを閉じてください。", "번역이나 음악을 전환하기 전에 게임을 닫으세요.",
        "Cierra el juego antes de cambiar traducciones o música.", "Закройте игру, прежде чем переключать переводы или музыку.", "Feche o jogo antes de alternar traduções ou músicas.", "Κλείστε το παιχνίδι πριν αλλάξετε μεταφράσεις ή μουσική.",
        "Schließe das Spiel, bevor du Übersetzungen oder Musik umschaltest.", "Fermez le jeu avant de changer de traduction ou de musique.", "Fermez le jeu avant de changer de traduction ou de musique.", "Zamknij grę przed przełączaniem tłumaczeń lub muzyki.", "Закрийте гру, перш ніж перемикати переклади чи музику.";
    games_own_dropbox_folder: "That is the game's own user-dropbox folder. Choose another one.", "这是游戏自身的 user-dropbox 文件夹，请另选一个。", "這是遊戲本身的 user-dropbox 資料夾，請另選一個。", "そこはゲーム本体の user-dropbox フォルダーです。別の場所を選んでください。", "그곳은 게임 자체의 user-dropbox 폴더입니다. 다른 폴더를 선택하세요.",
        "Esa es la carpeta user-dropbox del propio juego. Elige otra.", "Это собственная папка user-dropbox игры. Выберите другую.", "Essa é a pasta user-dropbox do próprio jogo. Escolha outra.", "Αυτός είναι ο φάκελος user-dropbox του ίδιου του παιχνιδιού. Επιλέξτε άλλον.",
        "Das ist der eigene user-dropbox-Ordner des Spiels. Wähle einen anderen.", "C'est le dossier user-dropbox du jeu lui-même. Choisissez-en un autre.", "C'est le dossier user-dropbox du jeu lui-même. Choisissez-en un autre.", "To własny folder user-dropbox gry. Wybierz inny.", "Це власна тека user-dropbox гри. Виберіть іншу.";

    // Custom pilots.
    drop_pilot: "Drop a .glb onto this window to add a pilot.", "将 .glb 拖到此窗口即可添加驾驶员。", "將 .glb 拖到此視窗即可新增駕駛員。", ".glb をこのウィンドウにドロップするとパイロットを追加できます。", ".glb 파일을 이 창에 끌어다 놓으면 파일럿이 추가됩니다.",
        "Arrastra un .glb a esta ventana para añadir un piloto.", "Перетащите в это окно .glb, чтобы добавить пилота.", "Arraste um .glb para esta janela para adicionar um piloto.", "Σύρετε ένα .glb σε αυτό το παράθυρο για να προσθέσετε πιλότο.",
        "Ziehe eine .glb auf dieses Fenster, um einen Piloten hinzuzufügen.", "Glissez un .glb sur cette fenêtre pour ajouter un pilote.", "Glissez un .glb sur cette fenêtre pour ajouter un pilote.", "Upuść .glb na to okno, aby dodać pilota.", "Перетягніть .glb у це вікно, щоб додати пілота.";
    no_pilot_match: "No pilots match the filter.", "没有符合筛选条件的驾驶员。", "沒有符合篩選條件的駕駛員。", "条件に合うパイロットはいません。", "필터와 일치하는 파일럿이 없습니다.",
        "Ningún piloto coincide con el filtro.", "Нет пилотов, подходящих под фильтр.", "Nenhum piloto corresponde ao filtro.", "Κανένας πιλότος δεν ταιριάζει με το φίλτρο.",
        "Keine Piloten passen zum Filter.", "Aucun pilote ne correspond au filtre.", "Aucun pilote ne correspond au filtre.", "Żaden pilot nie pasuje do filtra.", "Жоден пілот не відповідає фільтру.";
    badge_unsaved: "UNSAVED", "未保存", "未儲存", "未保存", "저장 안 됨",
        "SIN GUARDAR", "НЕ СОХРАНЕНО", "NÃO SALVO", "ΜΗ ΑΠΟΘΗΚΕΥΜΕΝΟ",
        "UNGESPEICHERT", "NON ENREGISTRÉ", "NON ENREGISTRÉ", "NIEZAPISANE", "НЕ ЗБЕРЕЖЕНО";
    badge_added_in_game: "ADDED IN GAME", "游戏内添加", "遊戲內新增", "ゲーム内で追加", "게임에서 추가됨",
        "AÑADIDO EN EL JUEGO", "ДОБАВЛЕН В ИГРЕ", "ADICIONADO NO JOGO", "ΠΡΟΣΤΕΘΗΚΕ ΣΤΟ ΠΑΙΧΝΙΔΙ",
        "IM SPIEL HINZUGEFÜGT", "AJOUTÉ EN JEU", "AJOUTÉ EN JEU", "DODANY W GRZE", "ДОДАНО В ГРІ";
    pilot_off: "Not in the game. Tick the box to add it.", "不在游戏中。勾选即可添加。", "不在遊戲中。勾選即可新增。", "ゲームに入っていません。チェックすると追加します。", "게임에 없습니다. 체크하면 추가됩니다.",
        "No está en el juego. Marca la casilla para añadirlo.", "Не в игре. Поставьте галочку, чтобы добавить.", "Não está no jogo. Marque a caixa para adicionar.", "Δεν είναι στο παιχνίδι. Επιλέξτε το πλαίσιο για προσθήκη.",
        "Nicht im Spiel. Kästchen anhaken, um ihn hinzuzufügen.", "Pas dans le jeu. Cochez la case pour l'ajouter.", "Pas dans le jeu. Cochez la case pour l'ajouter.", "Nie ma w grze. Zaznacz pole, aby dodać.", "Немає в грі. Позначте, щоб додати.";
    pilot_linked: "Linked into the game. Untick the box to take it out.", "已链接到游戏中。取消勾选即可移出。", "已連結到遊戲中。取消勾選即可移出。", "ゲームにリンク中です。チェックを外すと取り除きます。", "게임에 링크되어 있습니다. 체크를 해제하면 제거됩니다.",
        "Enlazado al juego. Desmarca la casilla para quitarlo.", "Подключён к игре. Снимите галочку, чтобы убрать.", "Vinculado ao jogo. Desmarque a caixa para retirar.", "Συνδεδεμένος στο παιχνίδι. Αποεπιλέξτε το πλαίσιο για αφαίρεση.",
        "Ins Spiel verknüpft. Haken entfernen, um ihn herauszunehmen.", "Lié au jeu. Décochez la case pour le retirer.", "Lié au jeu. Décochez la case pour le retirer.", "Podłączony do gry. Odznacz pole, aby usunąć.", "Підключений до гри. Зніміть позначку, щоб прибрати.";
    pilot_in_game: "Added from the game's menu. Unticking moves it into your pilots folder.", "由游戏菜单添加。取消勾选会将其移到你的驾驶员文件夹。", "由遊戲選單新增。取消勾選會將其移到你的駕駛員資料夾。", "ゲームのメニューから追加されました。チェックを外すとパイロットフォルダーに移します。", "게임 메뉴에서 추가되었습니다. 체크를 해제하면 파일럿 폴더로 이동합니다.",
        "Añadido desde el menú del juego. Al desmarcarlo pasa a tu carpeta de pilotos.", "Добавлен из меню игры. При снятии отметки переместится в вашу папку пилотов.", "Adicionado pelo menu do jogo. Ao desmarcar, vai para a sua pasta de pilotos.", "Προστέθηκε από το μενού του παιχνιδιού. Η αποεπιλογή τον μεταφέρει στον φάκελο πιλότων σας.",
        "Über das Menü des Spiels hinzugefügt. Ohne Haken wandert er in deinen Pilotenordner.", "Ajouté depuis le menu du jeu. Le décocher le déplace dans votre dossier des pilotes.", "Ajouté depuis le menu du jeu. Le décocher le déplace dans votre dossier des pilotes.", "Dodany z menu gry. Odznaczenie przenosi go do twojego folderu pilotów.", "Доданий з меню гри. Зняття позначки переносить його у вашу теку пілотів.";
    help_drop_pilot: "Drop a .glb onto this window to add it.", "将 .glb 拖到此窗口即可添加。", "將 .glb 拖到此視窗即可新增。", ".glb をこのウィンドウにドロップすると追加されます。", ".glb 파일을 이 창에 끌어다 놓으면 추가됩니다.",
        "Arrastra un .glb a esta ventana para añadirlo.", "Перетащите в это окно .glb, чтобы добавить его.", "Arraste um .glb para esta janela para adicioná-lo.", "Σύρετε ένα .glb σε αυτό το παράθυρο για προσθήκη.",
        "Ziehe eine .glb auf dieses Fenster, um sie hinzuzufügen.", "Glissez un .glb sur cette fenêtre pour l'ajouter.", "Glissez un .glb sur cette fenêtre pour l'ajouter.", "Upuść .glb na to okno, aby dodać.", "Перетягніть .glb у це вікно, щоб додати.";
    help_preview_pilot: "Click a row to preview it, with Shift or Ctrl to select more. Right-click to find or delete it.", "点击一行即可预览，按住 Shift 或 Ctrl 可多选。右键可查找或删除。", "點一下列即可預覽，按住 Shift 或 Ctrl 可多選。按右鍵可尋找或刪除。", "行をクリックでプレビュー、Shift や Ctrl で複数選択できます。右クリックで場所の表示や削除ができます。", "행을 클릭하면 미리 보기하고 Shift 또는 Ctrl로 여러 개를 선택할 수 있습니다. 오른쪽 클릭으로 위치 열기나 삭제를 할 수 있습니다.",
        "Haz clic en una fila para previsualizarlo, con Mayús o Ctrl para varios. Clic derecho para localizar o eliminar.", "Щёлкните строку для просмотра; Shift или Ctrl — для нескольких. Правый щелчок — найти или удалить.", "Clique em uma linha para pré-visualizar, com Shift ou Ctrl para várias. Clique com o botão direito para localizar ou excluir.", "Κάντε κλικ σε μια γραμμή για προεπισκόπηση, με Shift ή Ctrl για περισσότερες. Δεξί κλικ για εύρεση ή διαγραφή.",
        "Klicke eine Zeile an für die Vorschau, mit Umschalt oder Strg für mehrere. Rechtsklick zum Suchen oder Löschen.", "Cliquez sur une ligne pour l'aperçu, avec Maj ou Ctrl pour plusieurs. Clic droit pour localiser ou supprimer.", "Cliquez sur une ligne pour l'aperçu, avec Maj ou Ctrl pour plusieurs. Clic droit pour localiser ou supprimer.", "Kliknij wiersz, by zobaczyć podgląd; z Shift lub Ctrl – więcej. Prawy przycisk: lokalizacja lub usunięcie.", "Клацніть рядок для перегляду; з Shift або Ctrl — кілька. Правою кнопкою — знайти чи видалити.";
    help_tick_pilot: "A tick takes effect at once, with the game closed.", "勾选在游戏关闭时立即生效。", "勾選在遊戲關閉時立即生效。", "チェックはゲームを閉じていればすぐに反映されます。", "게임이 닫혀 있으면 체크가 즉시 적용됩니다.",
        "Una marca surte efecto al momento, con el juego cerrado.", "Отметка действует сразу, если игра закрыта.", "A marcação vale na hora, com o jogo fechado.", "Η επιλογή ισχύει αμέσως, με το παιχνίδι κλειστό.",
        "Ein Haken wirkt sofort, wenn das Spiel geschlossen ist.", "Une coche prend effet immédiatement, jeu fermé.", "Une coche prend effet immédiatement, jeu fermé.", "Zaznaczenie działa od razu, gdy gra jest zamknięta.", "Позначка діє одразу, якщо гру закрито.";
    help_pick_character: "Pick which character the pilot replaces in the game, under MODS > CUSTOM PILOTS.", "在游戏的 MODS > CUSTOM PILOTS 中选择驾驶员要替换的角色。", "在遊戲的 MODS > CUSTOM PILOTS 中選擇駕駛員要取代的角色。", "どのキャラクターと差し替えるかは、ゲームの MODS > CUSTOM PILOTS で選びます。", "파일럿이 대체할 캐릭터는 게임의 MODS > CUSTOM PILOTS에서 선택합니다.",
        "Elige en el juego a qué personaje sustituye el piloto, en MODS > CUSTOM PILOTS.", "Какого персонажа заменяет пилот, выбирается в игре: MODS > CUSTOM PILOTS.", "Escolha no jogo qual personagem o piloto substitui, em MODS > CUSTOM PILOTS.", "Επιλέξτε στο παιχνίδι ποιον χαρακτήρα αντικαθιστά ο πιλότος, στο MODS > CUSTOM PILOTS.",
        "Welche Figur der Pilot ersetzt, wählst du im Spiel unter MODS > CUSTOM PILOTS.", "Choisissez le personnage remplacé par le pilote dans le jeu, sous MODS > CUSTOM PILOTS.", "Choisissez le personnage remplacé par le pilote dans le jeu, sous MODS > CUSTOM PILOTS.", "Postać, którą zastępuje pilot, wybierzesz w grze: MODS > CUSTOM PILOTS.", "Якого персонажа замінює пілот, вибирається в грі: MODS > CUSTOM PILOTS.";
    click_pilot: "Click a pilot to preview it.", "点击驾驶员即可预览。", "點一下駕駛員即可預覽。", "パイロットをクリックするとプレビューします。", "파일럿을 클릭하면 미리 볼 수 있습니다.",
        "Haz clic en un piloto para previsualizarlo.", "Щёлкните пилота, чтобы посмотреть его.", "Clique em um piloto para pré-visualizar.", "Κάντε κλικ σε έναν πιλότο για προεπισκόπηση.",
        "Klicke einen Piloten an für die Vorschau.", "Cliquez sur un pilote pour l'afficher.", "Cliquez sur un pilote pour l'afficher.", "Kliknij pilota, aby zobaczyć podgląd.", "Клацніть пілота, щоб переглянути.";
    profile_image: "PROFILE IMAGE", "头像", "頭像", "プロフィール画像", "프로필 이미지",
        "IMAGEN DE PERFIL", "ИЗОБРАЖЕНИЕ ПРОФИЛЯ", "IMAGEM DE PERFIL", "ΕΙΚΟΝΑ ΠΡΟΦΙΛ",
        "PROFILBILD", "PHOTO DE PROFIL", "PHOTO DE PROFIL", "ZDJĘCIE PROFILOWE", "ЗОБРАЖЕННЯ ПРОФІЛЮ";
    preview_controls: "  Drag to rotate · scroll to zoom · right-drag to move · double-click to reset", "  拖动旋转 · 滚轮缩放 · 右键拖动平移 · 双击重置", "  拖曳旋轉 · 滾輪縮放 · 右鍵拖曳平移 · 按兩下重設", "  ドラッグで回転 · スクロールで拡大縮小 · 右ドラッグで移動 · ダブルクリックでリセット", "  끌어서 회전 · 스크롤로 확대/축소 · 오른쪽 끌기로 이동 · 두 번 클릭으로 초기화",
        "  Arrastra para girar · rueda para zoom · arrastre derecho para mover · doble clic para restablecer", "  Тяните — вращение · колесо — масштаб · правой кнопкой — перемещение · двойной щелчок — сброс", "  Arraste para girar · role para zoom · arraste com o botão direito para mover · clique duplo para redefinir", "  Σύρετε για περιστροφή · κύλιση για ζουμ · δεξί σύρσιμο για μετακίνηση · διπλό κλικ για επαναφορά",
        "  Ziehen: drehen · Scrollen: zoomen · Rechts ziehen: verschieben · Doppelklick: zurücksetzen", "  Glisser : pivoter · molette : zoom · glisser droit : déplacer · double-clic : réinitialiser", "  Glisser : pivoter · molette : zoom · glisser droit : déplacer · double-clic : réinitialiser", "  Przeciągnij: obrót · kółko: zoom · prawym: przesuwanie · dwuklik: reset", "  Тягніть — обертання · колесо — масштаб · правою кнопкою — переміщення · подвійний клік — скидання";
    background: "BACKGROUND", "背景设定", "背景設定", "背景設定", "배경 설정",
        "HISTORIA", "БИОГРАФИЯ", "HISTÓRICO", "ΙΣΤΟΡΙΚΟ",
        "HINTERGRUND", "HISTOIRE", "HISTOIRE", "TŁO POSTACI", "ПЕРЕДІСТОРІЯ";
    fix_by_hand: "Fix the file by hand. The manager won't write over it.", "请手动修复该文件。管理器不会覆盖它。", "請手動修復該檔案。管理器不會覆寫它。", "ファイルを手動で直してください。マネージャーは上書きしません。", "파일을 직접 수정하세요. 매니저는 이 파일을 덮어쓰지 않습니다.",
        "Corrige el archivo a mano. El gestor no lo sobrescribirá.", "Исправьте файл вручную. Менеджер не будет его перезаписывать.", "Corrija o arquivo manualmente. O gerenciador não vai sobrescrevê-lo.", "Διορθώστε το αρχείο χειροκίνητα. Ο διαχειριστής δεν θα το αντικαταστήσει.",
        "Korrigiere die Datei von Hand. Der Manager überschreibt sie nicht.", "Corrigez le fichier à la main. Le gestionnaire ne l'écrasera pas.", "Corrigez le fichier à la main. Le gestionnaire ne l'écrasera pas.", "Popraw plik ręcznie. Menedżer go nie nadpisze.", "Виправте файл вручну. Менеджер його не перезапише.";
    background_hint: "Who this pilot is and how they talk, for the game's AI chat.", "这位驾驶员是谁、说话方式如何，供游戏的 AI 聊天使用。", "這位駕駛員是誰、說話方式如何，供遊戲的 AI 聊天使用。", "このパイロットの人物像や話し方。ゲームのAIチャットで使われます。", "이 파일럿의 인물상과 말투로, 게임의 AI 채팅에 사용됩니다.",
        "Quién es este piloto y cómo habla, para el chat con IA del juego.", "Кто этот пилот и как он говорит — для ИИ-чата игры.", "Quem é este piloto e como fala, para o chat com IA do jogo.", "Ποιος είναι αυτός ο πιλότος και πώς μιλά, για τη συνομιλία AI του παιχνιδιού.",
        "Wer dieser Pilot ist und wie er spricht, für den KI-Chat des Spiels.", "Qui est ce pilote et comment il parle, pour le chat IA du jeu.", "Qui est ce pilote et comment il parle, pour le chat IA du jeu.", "Kim jest ten pilot i jak mówi – dla czatu SI w grze.", "Хто цей пілот і як він говорить — для ШІ-чату гри.";

    // A custom pilot's flying and fighting style.
    fighting_style: "FIGHTING STYLE", "战斗风格", "戰鬥風格", "戦闘スタイル", "전투 스타일",
        "ESTILO DE COMBATE", "СТИЛЬ БОЯ", "ESTILO DE LUTA", "ΣΤΙΛ ΜΑΧΗΣ",
        "KAMPFSTIL", "STYLE DE COMBAT", "STYLE DE COMBAT", "STYL WALKI", "СТИЛЬ БОЮ";
    pilot_style_applies: "Applies to the recruit this pilot replaces. In multiplayer, the host's file decides.", "适用于此驾驶员所替换的新兵。多人游戏中以房主的文件为准。", "適用於此駕駛員所取代的新兵。多人遊戲中以房主的檔案為準。", "このパイロットが置き換える新兵に適用されます。マルチプレイではホストのファイルが優先されます。", "이 파일럿이 대체하는 신병에게 적용됩니다. 멀티플레이에서는 호스트의 파일을 따릅니다.",
        "Se aplica al recluta que este piloto sustituye. En multijugador decide el archivo del anfitrión.", "Применяется к новобранцу, которого заменяет этот пилот. В мультиплеере решает файл хоста.", "Vale para o recruta que este piloto substitui. No multijogador, o arquivo do host decide.", "Ισχύει για τον νεοσύλλεκτο που αντικαθιστά αυτός ο πιλότος. Στο παιχνίδι πολλών παικτών αποφασίζει το αρχείο του host.",
        "Gilt für den Rekruten, den dieser Pilot ersetzt. Im Mehrspieler entscheidet die Datei des Hosts.", "S'applique à la recrue que ce pilote remplace. En multijoueur, le fichier de l'hôte fait foi.", "S'applique à la recrue que ce pilote remplace. En multijoueur, le fichier de l'hôte fait foi.", "Dotyczy rekruta, którego zastępuje ten pilot. W grze wieloosobowej decyduje plik hosta.", "Застосовується до новобранця, якого замінює цей пілот. У мережевій грі вирішує файл хоста.";
    pilot_name: "Name", "名称", "名稱", "名前", "이름",
        "Nombre", "Название", "Nome", "Όνομα",
        "Name", "Nom", "Nom", "Nazwa", "Назва";
    pilot_height: "Height", "身高", "身高", "身長", "키",
        "Altura", "Высота", "Altura", "Ύψος",
        "Höhe", "Hauteur", "Hauteur", "Wysokość", "Висота";
    fights_at: "Fights at", "交战距离", "交戰距離", "戦う距離", "교전 거리",
        "Combate a", "Дистанция боя", "Luta a", "Μάχεται σε",
        "Kämpft auf", "Combat à", "Combat à", "Walczy na dystansie", "Дистанція бою";
    range_class: "Class", "按职级", "依職級", "クラス準拠", "등급 기본",
        "Clase", "Класс", "Classe", "Κλάση",
        "Klasse", "Classe", "Classe", "Klasa", "Клас";
    range_close: "Close", "近距离", "近距離", "近距離", "근거리",
        "Cerrar", "Закрыть", "Fechar", "Κλείσιμο",
        "Schließen", "Fermer", "Fermer", "Zamknij", "Закрити";
    range_mid: "Mid", "中距离", "中距離", "中距離", "중거리",
        "Media", "Средняя", "Média", "Μέση",
        "Mittel", "Moyenne", "Moyenne", "Średni", "Середня";
    range_long: "Long", "远距离", "遠距離", "遠距離", "원거리",
        "Larga", "Дальняя", "Longa", "Μακρινή",
        "Weit", "Longue", "Longue", "Daleki", "Дальня";
    takes_up_sword: "Takes up the sword", "拔刀几率", "拔刀機率", "剣を抜く確率", "검을 뽑을 확률",
        "Empuña la espada", "Берётся за меч", "Saca a espada", "Πιάνει το σπαθί",
        "Greift zum Schwert", "Dégaine l'épée", "Dégaine l'épée", "Sięga po miecz", "Береться за меч";
    class_default: "Class default", "职级默认", "職級預設", "クラスの既定値", "등급 기본값",
        "Según la clase", "По классу", "Padrão da classe", "Προεπιλογή κλάσης",
        "Klassenstandard", "Défaut de la classe", "Défaut de la classe", "Domyślne dla klasy", "За класом";
    leave_to_class: "Leave this to the pilot's class", "交给驾驶员职级决定", "交給駕駛員職級決定", "パイロットのクラスに任せます", "파일럿 등급에 맡깁니다",
        "Dejarlo a la clase del piloto", "Оставить на усмотрение класса пилота", "Deixar para a classe do piloto", "Να το καθορίζει η κλάση του πιλότου",
        "Der Klasse des Piloten überlassen", "Laisser la classe du pilote décider", "Laisser la classe du pilote décider", "Zostaw to klasie pilota", "Залишити на розсуд класу пілота";
    advanced: "Advanced", "高级", "進階", "詳細設定", "고급",
        "Avanzado", "Дополнительно", "Avançado", "Για προχωρημένους",
        "Erweitert", "Avancé", "Avancé", "Zaawansowane", "Додатково";
    flying_and_shooting: "Flying and shooting", "飞行与射击", "飛行與射擊", "飛行と射撃", "비행과 사격",
        "Vuelo y disparo", "Полёт и стрельба", "Voo e tiro", "Πτήση και βολή",
        "Fliegen und Schießen", "Vol et tir", "Vol et tir", "Latanie i strzelanie", "Політ і стрільба";
    sword_values: "Sword", "剑术", "劍術", "剣", "검술",
        "Espada", "Меч", "Espada", "Σπαθί",
        "Schwert", "Épée", "Épée", "Miecz", "Меч";
    lower_is_better: "Lower is better", "越低越好", "越低越好", "低いほど良い", "낮을수록 좋음",
        "Menor es mejor", "Чем меньше, тем лучше", "Menor é melhor", "Το χαμηλότερο είναι καλύτερο",
        "Niedriger ist besser", "Plus bas, c'est mieux", "Plus bas, c'est mieux", "Im mniej, tym lepiej", "Чим менше, тим краще";
    higher_is_better: "Higher is better", "越高越好", "越高越好", "高いほど良い", "높을수록 좋음",
        "Mayor es mejor", "Чем больше, тем лучше", "Maior é melhor", "Το υψηλότερο είναι καλύτερο",
        "Höher ist besser", "Plus haut, c'est mieux", "Plus haut, c'est mieux", "Im więcej, tym lepiej", "Чим більше, тим краще";
    span_shortest: "Shortest", "最短", "最短", "最短", "최단",
        "Mínimo", "Минимум", "Mais curto", "Ελάχιστο",
        "Kürzeste", "Le plus court", "Le plus court", "Najkrócej", "Найменше";
    span_longest: "Longest", "最长", "最長", "最長", "최장",
        "Máximo", "Максимум", "Mais longo", "Μέγιστο",
        "Längste", "Le plus long", "Le plus long", "Najdłużej", "Найбільше";
    ai_react: "Reaction time", "反应时间", "反應時間", "反応時間", "반응 시간",
        "Tiempo de reacción", "Время реакции", "Tempo de reação", "Χρόνος αντίδρασης",
        "Reaktionszeit", "Temps de réaction", "Temps de réaction", "Czas reakcji", "Час реакції";
    ai_react_help: "Multiplies its reaction times: firing on a new target, reading a charge, raising the shield.", "反应时间的倍率：向新目标开火、识破冲锋、举盾。", "反應時間的倍率：向新目標開火、看破衝鋒、舉盾。", "反応時間の倍率です。新しい目標への射撃、突撃の察知、盾を構える動作に効きます。", "반응 시간 배율입니다. 새 목표 사격, 돌진 간파, 방패 들기에 적용됩니다.",
        "Multiplica sus tiempos de reacción: disparar a un objetivo nuevo, leer una carga, levantar el escudo.", "Умножает время реакции: огонь по новой цели, распознавание тарана, подъём щита.", "Multiplica os tempos de reação: atirar num alvo novo, ler uma investida, erguer o escudo.", "Πολλαπλασιάζει τους χρόνους αντίδρασης: βολή σε νέο στόχο, ανάγνωση εφόδου, σήκωμα ασπίδας.",
        "Vervielfacht die Reaktionszeiten: auf ein neues Ziel feuern, einen Ansturm erkennen, den Schild heben.", "Multiplie ses temps de réaction : tirer sur une nouvelle cible, lire une charge, lever le bouclier.", "Multiplie ses temps de réaction : tirer sur une nouvelle cible, lire une charge, lever le bouclier.", "Mnoży czasy reakcji: strzał do nowego celu, odczytanie szarży, uniesienie tarczy.", "Множить час реакції: вогонь по новій цілі, розпізнавання тарану, підняття щита.";
    ai_aim_turn: "Aim speed", "瞄准速度", "瞄準速度", "照準速度", "조준 속도",
        "Velocidad de puntería", "Скорость прицеливания", "Velocidade da mira", "Ταχύτητα σκόπευσης",
        "Zielgeschwindigkeit", "Vitesse de visée", "Vitesse de visée", "Szybkość celowania", "Швидкість прицілювання";
    ai_aim_turn_help: "Multiplies how fast its aim swings onto a target (110 degrees a second at 1).", "瞄准转向目标的速度倍率（1 时为每秒 110 度）。", "瞄準轉向目標的速度倍率（1 時為每秒 110 度）。", "照準が目標へ向く速さの倍率です（1 で毎秒 110 度）。", "조준이 목표로 돌아가는 속도 배율입니다(1일 때 초당 110도).",
        "Multiplica la rapidez con que su puntería gira hacia un objetivo (110 grados por segundo con 1).", "Умножает скорость наведения на цель (110 градусов в секунду при 1).", "Multiplica a rapidez com que a mira gira até o alvo (110 graus por segundo em 1).", "Πολλαπλασιάζει το πόσο γρήγορα στρέφεται η σκόπευση στον στόχο (110 μοίρες το δευτερόλεπτο στο 1).",
        "Vervielfacht, wie schnell das Zielen auf ein Ziel schwenkt (110 Grad pro Sekunde bei 1).", "Multiplie la vitesse à laquelle sa visée se porte sur une cible (110 degrés par seconde à 1).", "Multiplie la vitesse à laquelle sa visée se porte sur une cible (110 degrés par seconde à 1).", "Mnoży szybkość obracania celownika na cel (110 stopni na sekundę przy 1).", "Множить швидкість наведення на ціль (110 градусів за секунду при 1).";
    ai_wobble: "Aim tremor", "瞄准抖动", "瞄準晃動", "照準のぶれ", "조준 떨림",
        "Temblor de puntería", "Дрожание прицела", "Tremor da mira", "Τρέμουλο σκόπευσης",
        "Zielzittern", "Tremblement de visée", "Tremblement de visée", "Drżenie celownika", "Тремтіння прицілу";
    ai_wobble_help: "Multiplies the aim's tremor (1.1 degrees at 1).", "瞄准抖动的倍率（1 时为 1.1 度）。", "瞄準晃動的倍率（1 時為 1.1 度）。", "照準の震えの倍率です（1 で 1.1 度）。", "조준 떨림 배율입니다(1일 때 1.1도).",
        "Multiplica el temblor de la puntería (1,1 grados con 1).", "Умножает дрожание прицела (1,1 градуса при 1).", "Multiplica o tremor da mira (1,1 grau em 1).", "Πολλαπλασιάζει το τρέμουλο της σκόπευσης (1,1 μοίρες στο 1).",
        "Vervielfacht das Zielzittern (1,1 Grad bei 1).", "Multiplie le tremblement de la visée (1,1 degré à 1).", "Multiplie le tremblement de la visée (1,1 degré à 1).", "Mnoży drżenie celownika (1,1 stopnia przy 1).", "Множить тремтіння прицілу (1,1 градуса при 1).";
    ai_spread: "Extra spread", "额外散布", "額外散布", "追加の拡散", "추가 탄퍼짐",
        "Dispersión extra", "Дополнительный разброс", "Dispersão extra", "Πρόσθετη διασπορά",
        "Zusätzliche Streuung", "Dispersion en plus", "Dispersion en plus", "Dodatkowy rozrzut", "Додатковий розкид";
    ai_spread_help: "Extra spread on every shot, in radians, on top of the gun's own.", "每次射击在枪械自身之外增加的散布（弧度）。", "每次射擊在槍械本身之外增加的散布（弧度）。", "銃本来の拡散に加えて、1発ごとに足される拡散（ラジアン）です。", "총 자체의 탄퍼짐에 더해 매 발에 추가되는 탄퍼짐(라디안)입니다.",
        "Dispersión extra en cada disparo, en radianes, además de la del arma.", "Добавочный разброс каждого выстрела в радианах поверх разброса оружия.", "Dispersão extra em cada tiro, em radianos, além da própria arma.", "Πρόσθετη διασπορά σε κάθε βολή, σε ακτίνια, επιπλέον εκείνης του όπλου.",
        "Zusätzliche Streuung jedes Schusses in Radiant, zusätzlich zu der der Waffe.", "Dispersion ajoutée à chaque tir, en radians, en plus de celle de l'arme.", "Dispersion ajoutée à chaque tir, en radians, en plus de celle de l'arme.", "Dodatkowy rozrzut każdego strzału, w radianach, ponad rozrzut broni.", "Додатковий розкид кожного пострілу в радіанах понад розкид зброї.";
    ai_lead_err: "Lead error", "提前量误差", "前置量誤差", "偏差射撃の誤差", "예측 사격 오차",
        "Error de anticipación", "Ошибка упреждения", "Erro de antecipação", "Σφάλμα προσκόπευσης",
        "Vorhaltefehler", "Erreur d'anticipation", "Erreur d'anticipation", "Błąd wyprzedzenia", "Похибка випередження";
    ai_lead_err_help: "A per-target aim error, in radians: leading a target badly.", "每个目标的瞄准误差（弧度）：提前量打得差。", "每個目標的瞄準誤差（弧度）：前置量抓得差。", "目標ごとの照準誤差（ラジアン）です。偏差射撃が下手になります。", "목표마다 생기는 조준 오차(라디안)로, 예측 사격이 서툴러집니다.",
        "Un error de puntería por objetivo, en radianes: anticipa mal los blancos.", "Ошибка прицела по каждой цели в радианах: плохое упреждение.", "Um erro de mira por alvo, em radianos: antecipa mal o alvo.", "Σφάλμα σκόπευσης ανά στόχο, σε ακτίνια: κακή προσκόπευση.",
        "Ein Zielfehler je Ziel in Radiant: schlechtes Vorhalten.", "Une erreur de visée par cible, en radians : il anticipe mal.", "Une erreur de visée par cible, en radians : il anticipe mal.", "Błąd celowania dla każdego celu, w radianach: złe wyprzedzenie.", "Похибка прицілу для кожної цілі в радіанах: погане випередження.";
    ai_fire_cone: "Fire cone", "开火角度", "開火角度", "射撃許容角", "사격 허용각",
        "Cono de fuego", "Конус огня", "Cone de tiro", "Κώνος πυρός",
        "Feuerkegel", "Cône de tir", "Cône de tir", "Stożek ognia", "Конус вогню";
    ai_fire_cone_help: "Degrees its aim may be off the target before it fires. Lower wastes fewer rounds.", "开火时瞄准允许偏离目标的角度。越低浪费弹药越少。", "開火時瞄準容許偏離目標的角度。越低浪費彈藥越少。", "照準が目標からこの角度以内なら撃ちます。小さいほど無駄弾が減ります。", "조준이 목표에서 이 각도 안이면 발사합니다. 낮을수록 낭비되는 탄이 적습니다.",
        "Grados que su puntería puede desviarse del objetivo antes de disparar. Menor desperdicia menos munición.", "На сколько градусов прицел может отклоняться от цели при открытии огня. Меньше — меньше расход боезапаса.", "Graus que a mira pode estar fora do alvo ao atirar. Menor desperdiça menos munição.", "Μοίρες που η σκόπευση μπορεί να απέχει από τον στόχο πριν ρίξει. Χαμηλότερα σπαταλά λιγότερα πυρομαχικά.",
        "Grad, die das Zielen beim Feuern abweichen darf. Niedriger verschwendet weniger Munition.", "Degrés d'écart tolérés avant de tirer. Plus bas gaspille moins de munitions.", "Degrés d'écart tolérés avant de tirer. Plus bas gaspille moins de munitions.", "O ile stopni celownik może odbiegać od celu przed strzałem. Mniej to mniej zmarnowanej amunicji.", "На скільки градусів приціл може відхилятися від цілі перед пострілом. Менше — менше марних набоїв.";
    ai_poor_pick: "Poor target pick", "误选目标", "誤選目標", "目標の選び損ね", "목표 선정 실수",
        "Mala elección de objetivo", "Плохой выбор цели", "Má escolha de alvo", "Κακή επιλογή στόχου",
        "Schlechte Zielwahl", "Mauvais choix de cible", "Mauvais choix de cible", "Słaby wybór celu", "Невдалий вибір цілі";
    ai_poor_pick_help: "Chance a new target is just whatever is nearby, not the best one.", "新目标只是附近任意一个而非最佳目标的几率。", "新目標只是附近任意一個而非最佳目標的機率。", "最適な目標ではなく、近くのものを適当に狙う確率です。", "가장 좋은 목표가 아니라 근처의 아무 목표나 고를 확률입니다.",
        "Probabilidad de que un objetivo nuevo sea cualquiera cercano, no el mejor.", "Шанс, что новой целью станет что попало поблизости, а не лучшая.", "Chance de o novo alvo ser qualquer coisa por perto, não o melhor.", "Πιθανότητα ο νέος στόχος να είναι ό,τι βρίσκεται κοντά και όχι ο καλύτερος.",
        "Chance, dass ein neues Ziel einfach irgendetwas in der Nähe ist, nicht das beste.", "Probabilité que la nouvelle cible soit n'importe quoi à proximité, pas la meilleure.", "Probabilité que la nouvelle cible soit n'importe quoi à proximité, pas la meilleure.", "Szansa, że nowym celem będzie cokolwiek w pobliżu, a nie najlepszy.", "Шанс, що новою ціллю стане будь-що поблизу, а не найкраща.";
    ai_steer: "Formation pull", "编队归位", "編隊歸位", "編隊への復帰力", "편대 복귀력",
        "Atracción a la formación", "Тяга к строю", "Atração pela formação", "Έλξη σχηματισμού",
        "Formationsdrang", "Rappel en formation", "Rappel en formation", "Przyciąganie do szyku", "Тяга до строю";
    ai_steer_help: "Multiplies the pull back to its place in formation.", "返回编队位置的力度倍率。", "返回編隊位置的力度倍率。", "編隊の定位置へ戻る力の倍率です。", "편대 내 자기 위치로 돌아가는 힘의 배율입니다.",
        "Multiplica el tirón de vuelta a su puesto en la formación.", "Умножает тягу обратно на своё место в строю.", "Multiplica o puxão de volta ao lugar na formação.", "Πολλαπλασιάζει την έλξη πίσω στη θέση του στον σχηματισμό.",
        "Vervielfacht den Zug zurück zum Platz in der Formation.", "Multiplie le rappel vers sa place dans la formation.", "Multiplie le rappel vers sa place dans la formation.", "Mnoży przyciąganie z powrotem na miejsce w szyku.", "Множить тягу назад на своє місце в строю.";
    ai_damp: "Formation damping", "编队阻尼", "編隊阻尼", "編隊の減衰", "편대 감쇠",
        "Amortiguación de formación", "Демпфирование строя", "Amortecimento da formação", "Απόσβεση σχηματισμού",
        "Formationsdämpfung", "Amortissement de formation", "Amortissement de formation", "Tłumienie szyku", "Демпфування строю";
    ai_damp_help: "Multiplies formation damping: under 1 it overshoots its place.", "编队阻尼倍率：低于 1 会冲过自己的位置。", "編隊阻尼倍率：低於 1 會衝過自己的位置。", "編隊の減衰の倍率です。1 未満では定位置を行き過ぎます。", "편대 감쇠 배율입니다. 1 미만이면 자기 위치를 지나칩니다.",
        "Multiplica la amortiguación de formación: por debajo de 1 se pasa de su puesto.", "Умножает демпфирование строя: меньше 1 — проскакивает своё место.", "Multiplica o amortecimento da formação: abaixo de 1 ele passa do lugar.", "Πολλαπλασιάζει την απόσβεση σχηματισμού: κάτω από 1 προσπερνά τη θέση του.",
        "Vervielfacht die Formationsdämpfung: unter 1 schießt er über seinen Platz hinaus.", "Multiplie l'amortissement de formation : sous 1, il dépasse sa place.", "Multiplie l'amortissement de formation : sous 1, il dépasse sa place.", "Mnoży tłumienie szyku: poniżej 1 mija swoje miejsce.", "Множить демпфування строю: менше 1 — проскакує своє місце.";
    ai_drift: "Wander", "游移", "游移", "ふらつき", "배회",
        "Deriva", "Блуждание", "Vagueio", "Περιπλάνηση",
        "Umherschweifen", "Errance", "Errance", "Błądzenie", "Блукання";
    ai_drift_help: "Multiplies its wander round its place, and how far it strays from its fight spot.", "在自身位置周围游移以及偏离交战点距离的倍率。", "在自身位置周圍游移以及偏離交戰點距離的倍率。", "定位置まわりのふらつきと、戦闘位置から離れる距離の倍率です。", "제자리 주변의 배회와 전투 위치에서 벗어나는 거리의 배율입니다.",
        "Multiplica cuánto deambula alrededor de su puesto y cuánto se aleja de su posición de combate.", "Умножает блуждание вокруг своего места и отход от боевой позиции.", "Multiplica o quanto ele vagueia pelo lugar e se afasta do ponto de combate.", "Πολλαπλασιάζει την περιπλάνηση γύρω από τη θέση του και το πόσο απομακρύνεται από το σημείο μάχης.",
        "Vervielfacht das Umherschweifen um seinen Platz und die Entfernung vom Kampfpunkt.", "Multiplie son errance autour de sa place et son éloignement de son poste de combat.", "Multiplie son errance autour de sa place et son éloignement de son poste de combat.", "Mnoży błądzenie wokół miejsca i oddalanie się od punktu walki.", "Множить блукання навколо свого місця та відхід від бойової позиції.";
    ai_fight_accel: "Combat acceleration", "交战加速度", "交戰加速度", "戦闘中の加速", "전투 가속",
        "Aceleración en combate", "Боевое ускорение", "Aceleração em combate", "Επιτάχυνση μάχης",
        "Kampfbeschleunigung", "Accélération au combat", "Accélération au combat", "Przyspieszenie w walce", "Бойове прискорення";
    ai_fight_accel_help: "Multiplies its acceleration moving about the fight.", "战斗中移动加速度的倍率。", "戰鬥中移動加速度的倍率。", "戦闘中に動き回る際の加速度の倍率です。", "전투 중 이동 가속도 배율입니다.",
        "Multiplica su aceleración al moverse en combate.", "Умножает ускорение при манёврах в бою.", "Multiplica a aceleração ao se mover no combate.", "Πολλαπλασιάζει την επιτάχυνσή του όταν κινείται στη μάχη.",
        "Vervielfacht die Beschleunigung beim Bewegen im Kampf.", "Multiplie son accélération en manœuvrant au combat.", "Multiplie son accélération en manœuvrant au combat.", "Mnoży przyspieszenie podczas manewrów w walce.", "Множить прискорення під час маневрів у бою.";
    ai_order_lag: "Order lag", "跟令延迟", "跟令延遲", "指示への遅れ", "지시 지연",
        "Retraso ante órdenes", "Задержка приказа", "Atraso de ordem", "Καθυστέρηση εντολής",
        "Befehlsverzögerung", "Délai d'ordre", "Délai d'ordre", "Opóźnienie rozkazu", "Затримка наказу";
    ai_order_lag_help: "Seconds before it follows the lead's change of movement mode.", "长机切换移动模式后，跟随前的延迟秒数。", "長機切換移動模式後，跟隨前的延遲秒數。", "隊長が移動モードを変えてから従うまでの秒数です。", "편대장이 이동 모드를 바꾼 뒤 따르기까지 걸리는 시간(초)입니다.",
        "Segundos antes de seguir el cambio de modo de movimiento del líder.", "Через сколько секунд повторяет смену режима движения ведущего.", "Segundos até seguir a mudança de modo de movimento do líder.", "Δευτερόλεπτα πριν ακολουθήσει την αλλαγή τρόπου κίνησης του αρχηγού.",
        "Sekunden, bis er dem Wechsel des Bewegungsmodus des Führers folgt.", "Secondes avant de suivre le changement de mode de déplacement du leader.", "Secondes avant de suivre le changement de mode de déplacement du leader.", "Sekundy, zanim przejmie zmianę trybu ruchu prowadzącego.", "Секунди, перш ніж повторити зміну режиму руху ведучого.";
    ai_hesitate: "Hesitation", "迟疑", "遲疑", "ためらい", "망설임",
        "Vacilación", "Замешательство", "Hesitação", "Δισταγμός",
        "Zögern", "Hésitation", "Hésitation", "Wahanie", "Вагання";
    ai_hesitate_help: "Chance a second, while fighting, of a muddled 0.6-1.6 s stall.", "战斗中每秒发生 0.6-1.6 秒慌乱停滞的几率。", "戰鬥中每秒發生 0.6-1.6 秒慌亂停滯的機率。", "戦闘中、毎秒この確率で 0.6-1.6 秒まごつきます。", "전투 중 초당 이 확률로 0.6-1.6초 동안 허둥댑니다.",
        "Probabilidad por segundo, combatiendo, de un bloqueo de 0,6 a 1,6 s.", "Шанс в секунду во время боя растеряться на 0,6–1,6 с.", "Chance por segundo, em combate, de travar por 0,6 a 1,6 s.", "Πιθανότητα ανά δευτερόλεπτο, στη μάχη, να κολλήσει για 0,6-1,6 δ.",
        "Chance pro Sekunde im Kampf auf einen Aussetzer von 0,6 bis 1,6 s.", "Probabilité par seconde, au combat, d'un flottement de 0,6 à 1,6 s.", "Probabilité par seconde, au combat, d'un flottement de 0,6 à 1,6 s.", "Szansa na sekundę w walce na zagapienie trwające 0,6-1,6 s.", "Шанс за секунду в бою розгубитися на 0,6–1,6 с.";
    ai_freeze: "Grappler freeze", "抓击级面前僵直", "抓擊級面前僵直", "要撃級への硬直", "요격급 앞 경직",
        "Parálisis ante Grappler", "Ступор перед Grappler", "Travamento por Grappler", "Πάγωμα από Grappler",
        "Grappler-Starre", "Figement face au Grappler", "Figement face au Grappler", "Zamarcie przed Grapplerem", "Заціпеніння перед Grappler";
    ai_freeze_help: "The same stall chance while a Grappler-class is near its target.", "目标附近有要击级时发生同样停滞的几率。", "目標附近有要擊級時發生同樣停滯的機率。", "目標の近くに要撃級がいるときの硬直確率です。", "목표 근처에 요격급이 있을 때 같은 경직이 일어날 확률입니다.",
        "La misma probabilidad de bloqueo mientras un clase Grappler está cerca de su objetivo.", "Тот же шанс замешательства, пока Grappler рядом с его целью.", "A mesma chance de travar enquanto um classe Grappler está perto do alvo.", "Η ίδια πιθανότητα κολλήματος όσο ένας κλάσης Grappler είναι κοντά στον στόχο του.",
        "Dieselbe Aussetzer-Chance, während ein Grappler nahe an seinem Ziel ist.", "La même probabilité de flottement quand un Grappler est près de sa cible.", "La même probabilité de flottement quand un Grappler est près de sa cible.", "Ta sama szansa zagapienia, gdy Grappler jest blisko jego celu.", "Той самий шанс заціпеніння, поки Grappler поруч із його ціллю.";
    ai_fidget: "Weaving", "蛇行机动", "蛇行機動", "蛇行", "위빙",
        "Zigzagueo", "Змейка", "Ziguezague", "Ελιγμοί",
        "Schlängeln", "Zigzags", "Zigzags", "Kluczenie", "Змійка";
    ai_fidget_help: "Multiplies the weave round its flank spot (scripted story pilots only). Style, not skill.", "围绕侧翼位置蛇行的倍率（仅限剧情脚本驾驶员）。属于风格，并非技术。", "圍繞側翼位置蛇行的倍率（僅限劇情腳本駕駛員）。屬於風格，並非技術。", "側面位置まわりの蛇行の倍率です（ストーリーの脚本パイロットのみ）。腕ではなく癖です。", "측면 위치 주변의 위빙 배율입니다(스토리 연출 파일럿만 해당). 실력이 아닌 스타일입니다.",
        "Multiplica el zigzagueo alrededor de su posición de flanco (solo pilotos de la historia con guion). Estilo, no habilidad.", "Умножает змейку вокруг фланговой позиции (только сюжетные пилоты). Стиль, а не мастерство.", "Multiplica o ziguezague no ponto de flanco (só pilotos roteirizados da história). Estilo, não habilidade.", "Πολλαπλασιάζει τους ελιγμούς γύρω από τη θέση στα πλευρά (μόνο προκαθορισμένοι πιλότοι της ιστορίας). Ύφος, όχι ικανότητα.",
        "Vervielfacht das Schlängeln um die Flankenposition (nur geskriptete Story-Piloten). Stil, nicht Können.", "Multiplie les zigzags autour de sa position de flanc (pilotes scénarisés de l'histoire uniquement). Du style, pas du talent.", "Multiplie les zigzags autour de sa position de flanc (pilotes scénarisés de l'histoire uniquement). Du style, pas du talent.", "Mnoży kluczenie wokół pozycji na flance (tylko skryptowani piloci fabularni). Styl, nie umiejętność.", "Множить змійку навколо флангової позиції (лише сюжетні пілоти). Стиль, а не майстерність.";
    ai_dash: "Charge dodge", "闪避冲锋", "閃避衝鋒", "突撃回避", "돌진 회피",
        "Esquiva de carga", "Уклонение от тарана", "Esquiva de investida", "Αποφυγή εφόδου",
        "Ansturm ausweichen", "Esquive de charge", "Esquive de charge", "Unik przed szarżą", "Ухиляння від тарану";
    ai_dash_help: "Chance it dashes out of a Destroyer-class charge it has read.", "识破突击级冲锋后冲刺躲开的几率。", "看破突擊級衝鋒後衝刺躲開的機率。", "察知した突撃級の突撃をダッシュで避ける確率です。", "간파한 돌격급 돌진을 대시로 피할 확률입니다.",
        "Probabilidad de salir con un dash de la carga de un Destroyer que ha leído.", "Шанс уйти рывком от распознанного тарана Destroyer.", "Chance de escapar com um dash de uma investida de Destroyer que ele leu.", "Πιθανότητα να ξεφύγει με dash από έφοδο Destroyer που αντιλήφθηκε.",
        "Chance, per Dash einem erkannten Destroyer-Ansturm zu entkommen.", "Probabilité d'éviter d'un dash une charge de Destroyer anticipée.", "Probabilité d'éviter d'un dash une charge de Destroyer anticipée.", "Szansa na ucieczkę zrywem przed odczytaną szarżą Destroyera.", "Шанс ривком утекти від розпізнаного тарану Destroyer.";
    ai_qd_chain: "Dash chain", "连续瞬冲", "連續瞬衝", "クイックダッシュ連続数", "퀵 대시 연속",
        "Cadena de dashes", "Серия рывков", "Cadeia de dashes", "Αλυσίδα dash",
        "Dash-Kette", "Enchaînement de dashs", "Enchaînement de dashs", "Łańcuch zrywów", "Серія ривків";
    ai_qd_chain_help: "Quick dashes chained in one evasion.", "一次回避中连续发动的快速冲刺次数。", "一次迴避中連續發動的快速衝刺次數。", "1回の回避でつなぐクイックダッシュの数です。", "한 번의 회피에서 이어서 쓰는 퀵 대시 횟수입니다.",
        "Dashes rápidos encadenados en una evasión.", "Сколько быстрых рывков подряд за один уход.", "Dashes rápidos encadeados numa evasão.", "Γρήγορα dash στη σειρά σε μία διαφυγή.",
        "Schnelle Dashes in Folge bei einem Ausweichmanöver.", "Dashs rapides enchaînés lors d'une esquive.", "Dashs rapides enchaînés lors d'une esquive.", "Szybkie zrywy połączone w jednym uniku.", "Швидкі ривки поспіль за одне ухиляння.";
    ai_qd_combat: "Combat dashes", "战斗侧冲", "戰鬥側衝", "戦闘中の横ダッシュ", "전투 측면 대시",
        "Dashes de combate", "Боевые рывки", "Dashes de combate", "Dash μάχης",
        "Kampf-Dashes", "Dashs de combat", "Dashs de combat", "Zrywy bojowe", "Бойові ривки";
    ai_qd_combat_help: "Sideways quick-dashes a second with BETA within 110 m. Each costs propellant.", "BETA 在 110 米内时每秒的侧向快速冲刺次数。每次消耗推进剂。", "BETA 在 110 公尺內時每秒的側向快速衝刺次數。每次消耗推進劑。", "110 m 以内に BETA がいるときの毎秒の横クイックダッシュ回数です。推進剤を消費します。", "110m 안에 BETA가 있을 때 초당 측면 퀵 대시 횟수입니다. 추진제를 소모합니다.",
        "Dashes laterales por segundo con BETA a menos de 110 m. Cada uno gasta propelente.", "Боковые рывки в секунду при БЕТА ближе 110 м. Каждый тратит топливо.", "Dashes laterais por segundo com BETA a menos de 110 m. Cada um gasta propelente.", "Πλευρικά dash ανά δευτερόλεπτο με BETA σε απόσταση έως 110 m. Το καθένα καίει καύσιμο.",
        "Seitliche Dashes pro Sekunde bei BETA innerhalb von 110 m. Jeder kostet Treibstoff.", "Dashs latéraux par seconde avec des BETA à moins de 110 m. Chacun consomme du propergol.", "Dashs latéraux par seconde avec des BETA à moins de 110 m. Chacun consomme du propergol.", "Boczne zrywy na sekundę, gdy BETA są bliżej niż 110 m. Każdy zużywa paliwo.", "Бічні ривки за секунду, коли BETA ближче 110 м. Кожен витрачає паливо.";
    ai_jink: "Slam dodge", "闪避重击", "閃避重擊", "叩きつけ回避", "내려치기 회피",
        "Esquiva de embestida", "Уклонение от удара", "Esquiva de pancada", "Αποφυγή χτυπήματος",
        "Schlag ausweichen", "Esquive de coup", "Esquive de coup", "Unik przed ciosem", "Ухиляння від удару";
    ai_jink_help: "Multiplies its chance of reading a Grappler-class slam and jinking clear.", "识破要击级砸击并闪开的几率倍率。", "看破要擊級砸擊並閃開的機率倍率。", "要撃級の叩きつけを読んで避ける確率の倍率です。", "요격급의 내려치기를 읽고 피할 확률의 배율입니다.",
        "Multiplica su probabilidad de leer un golpe de un clase Grappler y apartarse.", "Умножает шанс распознать удар Grappler и увернуться.", "Multiplica a chance de ler a pancada de um Grappler e escapar.", "Πολλαπλασιάζει την πιθανότητα να αντιληφθεί χτύπημα Grappler και να ξεφύγει.",
        "Vervielfacht die Chance, einen Grappler-Schlag zu erkennen und auszuweichen.", "Multiplie sa probabilité d'anticiper un coup de Grappler et de s'écarter.", "Multiplie sa probabilité d'anticiper un coup de Grappler et de s'écarter.", "Mnoży szansę odczytania ciosu Grapplera i odskoczenia.", "Множить шанс розпізнати удар Grappler і відскочити.";
    ai_chaff_at: "Chaff delay", "箔条时机", "干擾絲時機", "チャフの遅れ", "채프 지연",
        "Retraso del chaff", "Задержка отстрела помех", "Atraso do chaff", "Καθυστέρηση αντιμέτρων",
        "Düppelverzögerung", "Délai des paillettes", "Délai des paillettes", "Opóźnienie dipoli", "Затримка перешкод";
    ai_chaff_at_help: "Seconds a Laser-class charges on it before it fires chaff.", "被光线级蓄能瞄准后，发射箔条前经过的秒数。", "被光線級蓄能瞄準後，發射干擾絲前經過的秒數。", "光線級の照射準備を受けてからチャフを撒くまでの秒数です。", "광선급이 조준 충전을 시작한 뒤 채프를 쏘기까지의 시간(초)입니다.",
        "Segundos que un clase Laser carga sobre él antes de que lance chaff.", "Сколько секунд Laser наводится на него до отстрела помех.", "Segundos que um classe Laser carrega nele antes de soltar chaff.", "Δευτερόλεπτα που ένας κλάσης Laser φορτίζει πάνω του πριν ρίξει αντίμετρα.",
        "Sekunden, die ein Laser auf ihn lädt, bevor er Düppel abwirft.", "Secondes de charge d'un Laser sur lui avant qu'il largue des paillettes.", "Secondes de charge d'un Laser sur lui avant qu'il largue des paillettes.", "Ile sekund Laser ładuje się na nim, zanim odpali dipole.", "Скільки секунд Laser наводиться на нього до відстрілу перешкод.";
    ai_flank: "Flanking", "侧翼进攻", "側翼進攻", "側面攻撃", "측면 공격",
        "Flanqueo", "Фланговый обход", "Flanqueio", "Πλευροκόπηση",
        "Flankieren", "Contournement", "Contournement", "Oskrzydlanie", "Обхід з флангу";
    ai_flank_help: "Aggressive flanking: its spot wider and further forward (scripted story pilots only). Higher is bolder.", "积极侧翼进攻：站位更宽更靠前（仅限剧情脚本驾驶员）。越高越大胆。", "積極側翼進攻：站位更寬更靠前（僅限劇情腳本駕駛員）。越高越大膽。", "積極的な回り込みで、位置がより広く前になります（ストーリーの脚本パイロットのみ）。高いほど大胆です。", "적극적인 측면 공격으로 위치가 더 넓고 앞쪽이 됩니다(스토리 연출 파일럿만 해당). 높을수록 대담합니다.",
        "Flanqueo agresivo: su puesto más abierto y más adelantado (solo pilotos de la historia con guion). Mayor es más audaz.", "Агрессивный обход: позиция шире и дальше вперёд (только сюжетные пилоты). Больше — смелее.", "Flanqueio agressivo: posição mais aberta e adiantada (só pilotos roteirizados da história). Maior é mais ousado.", "Επιθετική πλευροκόπηση: η θέση του πιο ανοιχτά και πιο μπροστά (μόνο προκαθορισμένοι πιλότοι της ιστορίας). Υψηλότερα σημαίνει τολμηρότερο.",
        "Aggressives Flankieren: Position weiter außen und weiter vorn (nur geskriptete Story-Piloten). Höher ist kühner.", "Contournement agressif : place plus large et plus avancée (pilotes scénarisés de l'histoire uniquement). Plus haut, c'est plus audacieux.", "Contournement agressif : place plus large et plus avancée (pilotes scénarisés de l'histoire uniquement). Plus haut, c'est plus audacieux.", "Agresywne oskrzydlanie: pozycja szerzej i bardziej z przodu (tylko skryptowani piloci fabularni). Więcej to śmielej.", "Агресивний обхід: позиція ширше й далі вперед (лише сюжетні пілоти). Більше — сміливіше.";
    ai_shake: "Shake-off interval", "甩脱间隔", "甩脫間隔", "振り払いの間隔", "떨쳐내기 간격",
        "Intervalo de sacudida", "Интервал стряхивания", "Intervalo de sacudida", "Διάστημα αποτίναξης",
        "Abschüttelintervall", "Intervalle de secousse", "Intervalle de secousse", "Odstęp strząsania", "Інтервал струшування";
    ai_shake_help: "Multiplies the time between the dodges that shake off clinging Tank-class.", "甩掉缠身战车级的闪避动作间隔倍率。", "甩掉纏身戰車級的閃避動作間隔倍率。", "取り付いた戦車級を振り払う回避の間隔の倍率です。", "달라붙은 전차급을 떨쳐내는 회피 동작 사이 시간의 배율입니다.",
        "Multiplica el tiempo entre las esquivas que se quitan de encima a los clase Tank aferrados.", "Умножает паузу между манёврами, стряхивающими вцепившихся Tank.", "Multiplica o tempo entre as esquivas que soltam os classe Tank agarrados.", "Πολλαπλασιάζει τον χρόνο ανάμεσα στους ελιγμούς που αποτινάζουν γαντζωμένους κλάσης Tank.",
        "Vervielfacht die Zeit zwischen den Manövern, die klammernde Tank-Klassen abschütteln.", "Multiplie le temps entre les esquives qui font lâcher les Tank accrochés.", "Multiplie le temps entre les esquives qui font lâcher les Tank accrochés.", "Mnoży czas między unikami strząsającymi uczepione Tanki.", "Множить паузу між маневрами, що струшують учеплених Tank.";
    ai_guard: "Covering fire", "掩护射击", "掩護射擊", "援護射撃", "엄호 사격",
        "Fuego de cobertura", "Огонь прикрытия", "Fogo de cobertura", "Πυρ κάλυψης",
        "Deckungsfeuer", "Tir de couverture", "Tir de couverture", "Ogień osłonowy", "Вогонь прикриття";
    ai_guard_help: "Shots a second it spends shooting Tank-class off a flight mate they cling to.", "每秒用于射掉缠住队友的战车级的射击次数。", "每秒用於射掉纏住隊友的戰車級的射擊次數。", "僚機に取り付いた戦車級を撃ち落とすための毎秒の射撃数です。", "아군에게 달라붙은 전차급을 떼어내기 위한 초당 사격 수입니다.",
        "Disparos por segundo que dedica a quitar clase Tank a un compañero de escuadrilla.", "Выстрелы в секунду по Tank, вцепившимся в напарника по звену.", "Tiros por segundo gastos atirando nos classe Tank agarrados a um colega de voo.", "Βολές ανά δευτερόλεπτο που ρίχνει για να διώξει κλάσης Tank από συμπτεριτή.",
        "Schüsse pro Sekunde, um Tank-Klassen von einem Rottenkameraden zu schießen.", "Tirs par seconde consacrés à dégager les Tank accrochés à un équipier.", "Tirs par seconde consacrés à dégager les Tank accrochés à un équipier.", "Strzały na sekundę w Tanki uczepione kolegi z klucza.", "Постріли за секунду по Tank, що вчепилися в напарника по ланці.";
    ai_hd: "Hard dash skill", "强力冲刺技巧", "強力衝刺技巧", "ハードダッシュの巧さ", "하드 대시 숙련",
        "Destreza con HARD DASH", "Владение HARD DASH", "Perícia no HARD DASH", "Δεξιότητα HARD DASH",
        "HARD-DASH-Geschick", "Maîtrise du HARD DASH", "Maîtrise du HARD DASH", "Biegłość w HARD DASH", "Вправність із HARD DASH";
    ai_hd_help: "How well it uses the HARD DASH: at the right moments, with fuel kept back.", "运用 HARD DASH 的熟练度：时机恰当并保留燃料。", "運用 HARD DASH 的熟練度：時機恰當並保留燃料。", "HARD DASH の使いこなしです。好機に使い、燃料を残します。", "HARD DASH를 얼마나 잘 쓰는지입니다. 알맞은 때에 쓰고 연료를 남깁니다.",
        "Lo bien que usa el HARD DASH: en los momentos justos y guardando combustible.", "Насколько умело использует HARD DASH: вовремя и с запасом топлива.", "Quão bem usa o HARD DASH: nos momentos certos, guardando combustível.", "Πόσο καλά χρησιμοποιεί το HARD DASH: στις σωστές στιγμές, κρατώντας καύσιμο.",
        "Wie gut er HARD DASH nutzt: im richtigen Moment und mit Treibstoffreserve.", "La qualité de son usage du HARD DASH : au bon moment, en gardant du carburant.", "La qualité de son usage du HARD DASH : au bon moment, en gardant du carburant.", "Jak dobrze używa HARD DASH: w odpowiednich chwilach, z zapasem paliwa.", "Наскільки вправно користується HARD DASH: вчасно й із запасом палива.";
    ai_reverse: "Reverse firing", "倒飞射击", "倒飛射擊", "後ろ向き射撃", "후진 사격",
        "Fuego en retroceso", "Стрельба задним ходом", "Tiro de ré", "Βολή με όπισθεν",
        "Rückwärtsfeuer", "Tir en marche arrière", "Tir en marche arrière", "Ogień na wstecznym", "Стрільба заднім ходом";
    ai_reverse_help: "Chance a look that, on a strike pass with BETA behind it, it turns and flies on backwards, firing.", "掠袭时 BETA 在身后，每次判断时转身倒飞射击的几率。", "掠襲時 BETA 在身後，每次判斷時轉身倒飛射擊的機率。", "一撃離脱で背後に BETA がいるとき、反転して後ろ向きに飛びながら撃つ確率です。", "타격 비행 중 뒤에 BETA가 있을 때 몸을 돌려 뒤로 날며 사격할 확률입니다.",
        "Probabilidad, en cada comprobación, de que en una pasada con BETA detrás gire y siga volando de espaldas, disparando.", "Шанс при каждой проверке, что на штурмовом проходе с БЕТА позади развернётся и полетит спиной вперёд, стреляя.", "Chance a cada checagem de, numa passada com BETA atrás, virar e seguir voando de ré, atirando.", "Πιθανότητα σε κάθε έλεγχο, σε πέρασμα με BETA πίσω του, να στραφεί και να συνεχίσει να πετά ανάποδα πυροβολώντας.",
        "Chance je Prüfung, dass er bei einem Angriffsflug mit BETA im Rücken wendet und rückwärts feuernd weiterfliegt.", "Probabilité à chaque contrôle, lors d'une passe avec des BETA derrière, de se retourner et de continuer à reculons en tirant.", "Probabilité à chaque contrôle, lors d'une passe avec des BETA derrière, de se retourner et de continuer à reculons en tirant.", "Szansa przy każdym sprawdzeniu, że w przelocie szturmowym z BETA za plecami obróci się i poleci tyłem, strzelając.", "Шанс за кожної перевірки, що під час штурмового проходу з BETA позаду розвернеться й полетить спиною вперед, стріляючи.";
    ai_blind: "Blind turn", "盲目转身", "盲目轉身", "確認なしの反転", "무확인 선회",
        "Giro a ciegas", "Разворот вслепую", "Curva às cegas", "Στροφή στα τυφλά",
        "Blinde Wende", "Virage à l'aveugle", "Virage à l'aveugle", "Zwrot na ślepo", "Розворот наосліп";
    ai_blind_help: "Chance it turns round without checking what's ahead.", "不确认前方情况就转身的几率。", "不確認前方情況就轉身的機率。", "前方を確かめずに反転する確率です。", "앞을 확인하지 않고 돌아설 확률입니다.",
        "Probabilidad de que gire sin mirar lo que tiene delante.", "Шанс развернуться, не проверив, что впереди.", "Chance de virar sem olhar o que há à frente.", "Πιθανότητα να στρίψει χωρίς να ελέγξει τι υπάρχει μπροστά.",
        "Chance, dass er wendet, ohne nach vorn zu prüfen.", "Probabilité qu'il se retourne sans vérifier ce qui est devant.", "Probabilité qu'il se retourne sans vérifier ce qui est devant.", "Szansa, że zawróci bez sprawdzenia, co jest przed nim.", "Шанс розвернутися, не перевіривши, що попереду.";
    ai_read: "Read delay", "应对延迟", "應對延遲", "見切りの遅れ", "대응 지연",
        "Retraso de lectura", "Задержка реакции на удар", "Atraso de leitura", "Καθυστέρηση ανάγνωσης",
        "Erkennungsverzögerung", "Délai de lecture", "Délai de lecture", "Opóźnienie odczytu", "Затримка зчитування";
    ai_read_help: "Seconds to act on a blow it has read. Also how soon it sees an opening and takes up the blade.", "识破攻击后做出反应的秒数。也决定发现破绽和拔刀的快慢。", "看破攻擊後做出反應的秒數。也決定發現破綻和拔刀的快慢。", "読んだ一撃に対応するまでの秒数です。隙を見つけて剣を抜く速さにも効きます。", "읽은 공격에 대응하기까지의 시간(초)입니다. 빈틈을 보고 검을 뽑는 속도에도 영향을 줍니다.",
        "Segundos en actuar ante un golpe que ha leído. También lo que tarda en ver un hueco y empuñar la hoja.", "Секунды до реакции на распознанный удар. Также — как быстро замечает брешь и берётся за клинок.", "Segundos para agir diante de um golpe lido. Também quão cedo vê uma abertura e saca a lâmina.", "Δευτερόλεπτα για να αντιδράσει σε χτύπημα που διάβασε. Επίσης πόσο νωρίς βλέπει άνοιγμα και πιάνει τη λεπίδα.",
        "Sekunden bis zur Reaktion auf einen erkannten Hieb. Auch, wie früh er eine Lücke sieht und die Klinge zieht.", "Secondes pour réagir à un coup lu. Aussi la rapidité à voir une ouverture et à prendre la lame.", "Secondes pour réagir à un coup lu. Aussi la rapidité à voir une ouverture et à prendre la lame.", "Sekundy do reakcji na odczytany cios. Także to, jak szybko dostrzega lukę i sięga po ostrze.", "Секунди до реакції на зчитаний удар. Також — як швидко помічає прогалину й береться за клинок.";
    ai_read_p: "Read chance", "识破几率", "看破機率", "見切り確率", "간파 확률",
        "Probabilidad de lectura", "Шанс распознать удар", "Chance de leitura", "Πιθανότητα ανάγνωσης",
        "Erkennungschance", "Probabilité de lecture", "Probabilité de lecture", "Szansa odczytu", "Шанс зчитати удар";
    ai_read_p_help: "Chance it reads a blow coming at all.", "能识破来袭攻击的几率。", "能看破來襲攻擊的機率。", "来る一撃を読める確率です。", "날아오는 공격을 읽어낼 확률입니다.",
        "Probabilidad de que llegue a ver venir un golpe.", "Шанс вообще заметить приближающийся удар.", "Chance de ele sequer perceber um golpe chegando.", "Πιθανότητα να αντιληφθεί καν ένα χτύπημα που έρχεται.",
        "Chance, dass er einen Hieb überhaupt kommen sieht.", "Probabilité qu'il voie seulement venir un coup.", "Probabilité qu'il voie seulement venir un coup.", "Szansa, że w ogóle zauważy nadchodzący cios.", "Шанс узагалі помітити удар, що насувається.";
    ai_parry: "Parry chance", "招架几率", "格擋機率", "受け流し確率", "쳐내기 확률",
        "Probabilidad de parada", "Шанс парирования", "Chance de aparar", "Πιθανότητα απόκρουσης",
        "Parierchance", "Probabilité de parade", "Probabilité de parade", "Szansa parowania", "Шанс парирування";
    ai_parry_help: "Chance it parries a blow it read, rather than guarding or dodging.", "对识破的攻击进行招架（而非格挡或闪避）的几率。", "對看破的攻擊進行格擋（而非防禦或閃避）的機率。", "読んだ一撃を、防御や回避ではなく受け流す確率です。", "읽은 공격을 막거나 피하지 않고 쳐낼 확률입니다.",
        "Probabilidad de que pare un golpe leído, en vez de cubrirse o esquivar.", "Шанс парировать распознанный удар вместо блока или уклонения.", "Chance de aparar um golpe lido, em vez de defender ou esquivar.", "Πιθανότητα να αποκρούσει ένα χτύπημα που διάβασε αντί να φυλαχτεί ή να το αποφύγει.",
        "Chance, einen erkannten Hieb zu parieren statt zu blocken oder auszuweichen.", "Probabilité qu'il pare un coup lu, au lieu de se garder ou d'esquiver.", "Probabilité qu'il pare un coup lu, au lieu de se garder ou d'esquiver.", "Szansa, że sparuje odczytany cios zamiast blokować lub unikać.", "Шанс парирувати зчитаний удар замість блоку чи ухиляння.";
    ai_timing: "Timing error", "时机误差", "時機誤差", "タイミング誤差", "타이밍 오차",
        "Error de sincronización", "Ошибка тайминга", "Erro de tempo", "Σφάλμα συγχρονισμού",
        "Timingfehler", "Erreur de timing", "Erreur de timing", "Błąd wyczucia czasu", "Похибка таймінгу";
    ai_timing_help: "Seconds of error in the timing of its parries, dodges and cuts.", "招架、闪避和斩击时机的误差秒数。", "格擋、閃避和斬擊時機的誤差秒數。", "受け流し、回避、斬撃のタイミングのずれ（秒）です。", "쳐내기, 회피, 베기 타이밍의 오차(초)입니다.",
        "Segundos de error en el momento de sus paradas, esquivas y cortes.", "Погрешность в секундах для парирований, уклонений и ударов.", "Segundos de erro no tempo de aparadas, esquivas e cortes.", "Δευτερόλεπτα σφάλματος στον συγχρονισμό αποκρούσεων, αποφυγών και κοψιμάτων.",
        "Zeitfehler in Sekunden bei Paraden, Ausweichen und Hieben.", "Secondes d'erreur dans le rythme de ses parades, esquives et coups.", "Secondes d'erreur dans le rythme de ses parades, esquives et coups.", "Błąd w sekundach przy parowaniach, unikach i cięciach.", "Похибка в секундах для парирувань, ухилянь і ударів.";
    ai_whiff: "Misjudged swing", "挥空几率", "揮空機率", "空振り確率", "헛스윙 확률",
        "Golpe mal medido", "Неверно рассчитанный удар", "Golpe mal calculado", "Κακοϋπολογισμένο χτύπημα",
        "Fehleingeschätzter Hieb", "Coup mal jugé", "Coup mal jugé", "Źle oceniony zamach", "Неправильно розрахований удар";
    ai_whiff_help: "Chance a second it misjudges the distance and swings from out of reach.", "每秒误判距离、在够不着处挥剑的几率。", "每秒誤判距離、在搆不著處揮劍的機率。", "毎秒この確率で間合いを誤り、届かない位置で振ります。", "초당 이 확률로 거리를 잘못 재 닿지 않는 곳에서 휘두릅니다.",
        "Probabilidad por segundo de juzgar mal la distancia y atacar fuera de alcance.", "Шанс в секунду ошибиться с дистанцией и ударить из недосягаемости.", "Chance por segundo de errar a distância e golpear fora de alcance.", "Πιθανότητα ανά δευτερόλεπτο να κρίνει λάθος την απόσταση και να χτυπήσει εκτός εμβέλειας.",
        "Chance pro Sekunde, die Entfernung falsch einzuschätzen und außer Reichweite zuzuschlagen.", "Probabilité par seconde de mal juger la distance et de frapper hors de portée.", "Probabilité par seconde de mal juger la distance et de frapper hors de portée.", "Szansa na sekundę, że źle oceni odległość i zamachnie się spoza zasięgu.", "Шанс за секунду помилитися з відстанню й ударити з недосяжної дистанції.";
    ai_space: "Spacing error", "间距误差", "間距誤差", "間合いの誤差", "간격 오차",
        "Error de distancia", "Ошибка дистанции", "Erro de distância", "Σφάλμα απόστασης",
        "Abstandsfehler", "Erreur de distance", "Erreur de distance", "Błąd dystansu", "Похибка дистанції";
    ai_space_help: "Metres of error in the distance it keeps from its foe and in its landings.", "与敌人保持的距离及落点的误差（米）。", "與敵人保持的距離及落點的誤差（公尺）。", "敵との間合いと着地点の誤差（メートル）です。", "적과 유지하는 거리와 착지 지점의 오차(미터)입니다.",
        "Metros de error en la distancia que guarda con su rival y en sus aterrizajes.", "Погрешность в метрах в дистанции до противника и при приземлениях.", "Metros de erro na distância do rival e nas aterrissagens.", "Μέτρα σφάλματος στην απόσταση από τον αντίπαλο και στις προσγειώσεις.",
        "Fehler in Metern beim Abstand zum Gegner und bei Landungen.", "Mètres d'erreur dans la distance gardée avec l'adversaire et à l'atterrissage.", "Mètres d'erreur dans la distance gardée avec l'adversaire et à l'atterrissage.", "Błąd w metrach w dystansie od przeciwnika i przy lądowaniach.", "Похибка в метрах у дистанції до противника та під час приземлень.";
    ai_tell: "Wind-up", "起手时间", "起手時間", "予備動作", "예비 동작",
        "Preparación", "Замах", "Preparação", "Προετοιμασία",
        "Ausholen", "Armement", "Armement", "Zamach", "Замах";
    ai_tell_help: "Seconds of wind-up before a cut: what a foe reads.", "斩击前的蓄势秒数，也是敌人能识破的部分。", "斬擊前的蓄勢秒數，也是敵人能看破的部分。", "斬る前の予備動作の秒数で、敵に読まれる部分です。", "베기 전 예비 동작 시간(초)으로, 적이 읽어내는 부분입니다.",
        "Segundos de preparación antes de un corte: lo que lee un rival.", "Секунды замаха перед ударом: то, что читает противник.", "Segundos de preparação antes de um corte: o que o rival lê.", "Δευτερόλεπτα προετοιμασίας πριν από κόψιμο: αυτό που διαβάζει ο αντίπαλος.",
        "Sekunden Ausholen vor einem Hieb: das, was der Gegner liest.", "Secondes d'armement avant un coup : ce que lit l'adversaire.", "Secondes d'armement avant un coup : ce que lit l'adversaire.", "Sekundy zamachu przed cięciem: to, co odczytuje przeciwnik.", "Секунди замаху перед ударом: те, що зчитує противник.";
    ai_vary: "Angle variety", "出招变化", "出招變化", "太刀筋の変化", "공격 각도 변화",
        "Variedad de ángulos", "Разнообразие углов", "Variedade de ângulos", "Ποικιλία γωνιών",
        "Winkelvielfalt", "Variété d'angles", "Variété d'angles", "Różnorodność kątów", "Різноманітність кутів";
    ai_vary_help: "Chance a cut comes from another angle than straight down, and how much it circles.", "斩击不从正上方劈下的几率，以及绕行的程度。", "斬擊不從正上方劈下的機率，以及繞行的程度。", "真上以外の角度から斬る確率と、回り込む度合いです。", "바로 위가 아닌 다른 각도에서 벨 확률과 맴도는 정도입니다.",
        "Probabilidad de que un corte venga desde otro ángulo que no sea de arriba abajo, y cuánto rodea.", "Шанс, что удар придёт не строго сверху, и насколько он кружит.", "Chance de o corte vir de outro ângulo que não de cima, e o quanto ele circula.", "Πιθανότητα το κόψιμο να έρθει από άλλη γωνία κι όχι ίσια από πάνω, και πόσο κυκλώνει.",
        "Chance, dass ein Hieb aus einem anderen Winkel als von oben kommt, und wie stark er umkreist.", "Probabilité qu'un coup vienne d'un autre angle que d'en haut, et ampleur de son contournement.", "Probabilité qu'un coup vienne d'un autre angle que d'en haut, et ampleur de son contournement.", "Szansa, że cięcie przyjdzie z innego kąta niż prosto z góry, i jak mocno krąży.", "Шанс, що удар прийде не прямо згори, і наскільки він кружляє.";
    ai_tempo: "Time between attacks", "攻击间隔", "攻擊間隔", "攻撃の間隔", "공격 간격",
        "Tiempo entre ataques", "Время между атаками", "Tempo entre ataques", "Χρόνος μεταξύ επιθέσεων",
        "Zeit zwischen Angriffen", "Temps entre les attaques", "Temps entre les attaques", "Czas między atakami", "Час між атаками";
    ai_tempo_help: "Seconds between its attacks, shortest and longest. Lower means more pressure.", "两次攻击之间的最短和最长秒数。越低压迫越强。", "兩次攻擊之間的最短和最長秒數。越低壓迫越強。", "攻撃の間隔の最短と最長（秒）です。短いほど圧力が増します。", "공격 사이의 최단·최장 시간(초)입니다. 짧을수록 압박이 강해집니다.",
        "Segundos entre sus ataques, mínimo y máximo. Menos significa más presión.", "Секунды между атаками, минимум и максимум. Меньше — сильнее натиск.", "Segundos entre os ataques, mínimo e máximo. Menos significa mais pressão.", "Δευτερόλεπτα ανάμεσα στις επιθέσεις, ελάχιστα και μέγιστα. Λιγότερα σημαίνουν περισσότερη πίεση.",
        "Sekunden zwischen Angriffen, kürzeste und längste. Niedriger bedeutet mehr Druck.", "Secondes entre ses attaques, minimum et maximum. Moins signifie plus de pression.", "Secondes entre ses attaques, minimum et maximum. Moins signifie plus de pression.", "Sekundy między atakami, najmniej i najwięcej. Mniej to większa presja.", "Секунди між атаками, мінімум і максимум. Менше — більший тиск.";
    ai_recover: "Recovery time", "硬直恢复", "硬直恢復", "硬直時間", "회복 시간",
        "Tiempo de recuperación", "Время восстановления", "Tempo de recuperação", "Χρόνος ανάκαμψης",
        "Erholungszeit", "Temps de récupération", "Temps de récupération", "Czas dochodzenia", "Час відновлення";
    ai_recover_help: "Multiplies its recovery after a cut, a parry stun or a hit.", "斩击、被招架硬直或受击后的恢复时间倍率。", "斬擊、被格擋硬直或受擊後的恢復時間倍率。", "斬撃後、受け流された硬直、被弾からの立て直し時間の倍率です。", "베기, 쳐내기 경직, 피격 후 회복 시간의 배율입니다.",
        "Multiplica su recuperación tras un corte, un aturdimiento por parada o un golpe recibido.", "Умножает восстановление после удара, оглушения от парирования или попадания.", "Multiplica a recuperação após um corte, um atordoamento por aparada ou um golpe.", "Πολλαπλασιάζει την ανάκαμψη μετά από κόψιμο, ζάλη από απόκρουση ή χτύπημα.",
        "Vervielfacht die Erholung nach Hieb, Parierbetäubung oder Treffer.", "Multiplie sa récupération après un coup porté, un étourdissement de parade ou un coup reçu.", "Multiplie sa récupération après un coup porté, un étourdissement de parade ou un coup reçu.", "Mnoży dochodzenie do siebie po cięciu, ogłuszeniu parowaniem lub trafieniu.", "Множить відновлення після удару, оглушення парируванням чи влучання.";
    ai_panic: "Panic", "慌乱", "慌亂", "パニック", "공황",
        "Pánico", "Паника", "Pânico", "Πανικός",
        "Panik", "Panique", "Panique", "Panika", "Паніка";
    ai_panic_help: "Chance a second under pressure that it panics: wild swings, or it bolts.", "受压时每秒陷入慌乱的几率：乱挥剑或逃跑。", "受壓時每秒陷入慌亂的機率：亂揮劍或逃跑。", "追い込まれた状態で毎秒この確率でパニックになり、剣を振り回すか逃げ出します。", "압박받는 동안 초당 이 확률로 공황에 빠져 마구 휘두르거나 달아납니다.",
        "Probabilidad por segundo, bajo presión, de entrar en pánico: tajos sin control o huida.", "Шанс в секунду под давлением запаниковать: беспорядочные удары или бегство.", "Chance por segundo, sob pressão, de entrar em pânico: golpes a esmo ou fuga.", "Πιθανότητα ανά δευτερόλεπτο, υπό πίεση, να πανικοβληθεί: άγρια χτυπήματα ή φυγή.",
        "Chance pro Sekunde unter Druck, in Panik zu geraten: wildes Hauen oder Flucht.", "Probabilité par seconde, sous pression, de paniquer : coups désordonnés ou fuite.", "Probabilité par seconde, sous pression, de paniquer : coups désordonnés ou fuite.", "Szansa na sekundę pod presją, że spanikuje: dzikie zamachy albo ucieczka.", "Шанс за секунду під тиском запанікувати: безладні удари або втеча.";
    ai_counter: "Counter chance", "反击几率", "反擊機率", "反撃確率", "반격 확률",
        "Probabilidad de contraataque", "Шанс контратаки", "Chance de contra-ataque", "Πιθανότητα αντεπίθεσης",
        "Konterchance", "Probabilité de riposte", "Probabilité de riposte", "Szansa kontry", "Шанс контратаки";
    ai_counter_help: "Chance it cuts straight back after a parry.", "招架后立刻回斩的几率。", "格擋後立刻回斬的機率。", "受け流した直後に斬り返す確率です。", "쳐낸 직후 바로 베어 되받을 확률입니다.",
        "Probabilidad de que corte de vuelta justo después de una parada.", "Шанс ударить в ответ сразу после парирования.", "Chance de cortar de volta logo após aparar.", "Πιθανότητα να ανταποδώσει κόψιμο αμέσως μετά από απόκρουση.",
        "Chance, direkt nach einer Parade zurückzuschlagen.", "Probabilité de riposter aussitôt après une parade.", "Probabilité de riposter aussitôt après une parade.", "Szansa na natychmiastowe cięcie po sparowaniu.", "Шанс ударити у відповідь одразу після парирування.";
    ai_tactics: "Fight sense", "战斗直觉", "戰鬥直覺", "戦闘勘", "전투 감각",
        "Sentido de combate", "Чутьё боя", "Senso de luta", "Αίσθηση μάχης",
        "Kampfgespür", "Sens du combat", "Sens du combat", "Wyczucie walki", "Чуття бою";
    ai_tactics_help: "Choosing its foe and mode. At 75% or more it waits out of a Fort-class's reach for its moment.", "选择敌人和打法的能力。75% 以上会在要塞级攻击范围外等待时机。", "選擇敵人和打法的能力。75% 以上會在要塞級攻擊範圍外等待時機。", "敵と戦い方を選ぶ力です。75% 以上では要塞級の間合いの外で好機を待ちます。", "적과 싸우는 방식을 고르는 능력입니다. 75% 이상이면 요새급의 사거리 밖에서 기회를 기다립니다.",
        "La elección de rival y modo. Con 75 % o más espera su momento fuera del alcance de un Fort.", "Выбор противника и режима. При 75 % и выше выжидает вне досягаемости Fort.", "A escolha do rival e do modo. Com 75% ou mais, espera o momento fora do alcance de um Fort.", "Η επιλογή αντιπάλου και τρόπου. Στο 75% και πάνω περιμένει τη στιγμή του εκτός εμβέλειας ενός Fort.",
        "Wahl von Gegner und Modus. Ab 75 % wartet er außer Reichweite eines Fort auf seinen Moment.", "Le choix de l'adversaire et du mode. À 75 % ou plus, il attend son moment hors de portée d'un Fort.", "Le choix de l'adversaire et du mode. À 75 % ou plus, il attend son moment hors de portée d'un Fort.", "Wybór przeciwnika i trybu. Od 75% czeka na swój moment poza zasięgiem Forta.", "Вибір противника й режиму. Від 75 % чекає свого моменту поза досяжністю Fort.";
    ai_pass_err: "Drive-by error", "掠袭误差", "掠襲誤差", "すれ違いの誤差", "통과 베기 오차",
        "Error en pasada", "Ошибка на пролёте", "Erro na passada", "Σφάλμα στο πέρασμα",
        "Vorbeiflugfehler", "Erreur de passe", "Erreur de passe", "Błąd przelotu", "Похибка на прольоті";
    ai_pass_err_help: "Metres of error in a drive-by's line and height.", "掠过斩击时路线和高度的误差（米）。", "掠過斬擊時路線和高度的誤差（公尺）。", "すれ違いざまの斬撃の進路と高さの誤差（メートル）です。", "지나가며 베는 경로와 높이의 오차(미터)입니다.",
        "Metros de error en la línea y altura de un ataque de pasada.", "Погрешность в метрах в траектории и высоте атаки на пролёте.", "Metros de erro na linha e na altura de uma passada.", "Μέτρα σφάλματος στη γραμμή και το ύψος ενός περάσματος.",
        "Fehler in Metern bei Linie und Höhe eines Vorbeiflugangriffs.", "Mètres d'erreur sur la trajectoire et la hauteur d'une passe.", "Mètres d'erreur sur la trajectoire et la hauteur d'une passe.", "Błąd w metrach w linii i wysokości ataku z przelotu.", "Похибка в метрах у траєкторії та висоті атаки на прольоті.";
    ai_lunge: "Lunge chance", "突进几率", "突進機率", "踏み込み確率", "돌진 베기 확률",
        "Probabilidad de embestida", "Шанс выпада", "Chance de investida", "Πιθανότητα εφόρμησης",
        "Ausfallchance", "Probabilité de ruée", "Probabilité de ruée", "Szansa doskoku", "Шанс випаду";
    ai_lunge_help: "Chance it boosts in over the last metres. Higher is more aggressive.", "最后几米喷射突进的几率。越高越具攻击性。", "最後幾公尺噴射突進的機率。越高越具攻擊性。", "最後の数メートルをブーストで詰める確率です。高いほど攻撃的です。", "마지막 몇 미터를 부스트로 파고들 확률입니다. 높을수록 공격적입니다.",
        "Probabilidad de que entre con boost en los últimos metros. Mayor es más agresivo.", "Шанс ворваться на ускорителях на последних метрах. Больше — агрессивнее.", "Chance de avançar com boost nos últimos metros. Maior é mais agressivo.", "Πιθανότητα να ορμήσει με boost στα τελευταία μέτρα. Υψηλότερα σημαίνει πιο επιθετικό.",
        "Chance, die letzten Meter per Boost zu überbrücken. Höher ist aggressiver.", "Probabilité de foncer au boost sur les derniers mètres. Plus haut, c'est plus agressif.", "Probabilité de foncer au boost sur les derniers mètres. Plus haut, c'est plus agressif.", "Szansa na dopalenie przez ostatnie metry. Więcej to agresywniej.", "Шанс увірватися на прискорювачах на останніх метрах. Більше — агресивніше.";
    ai_feint: "Feint chance", "佯攻几率", "佯攻機率", "フェイント確率", "속임 동작 확률",
        "Probabilidad de finta", "Шанс финта", "Chance de finta", "Πιθανότητα προσποίησης",
        "Finten-Chance", "Probabilité de feinte", "Probabilité de feinte", "Szansa zwodu", "Шанс фінту";
    ai_feint_help: "Chance a wind-up is a feint.", "起手动作是虚招的几率。", "起手動作是虛招的機率。", "予備動作がフェイントになる確率です。", "예비 동작이 속임수일 확률입니다.",
        "Probabilidad de que una preparación sea una finta.", "Шанс, что замах окажется финтом.", "Chance de uma preparação ser uma finta.", "Πιθανότητα η προετοιμασία να είναι προσποίηση.",
        "Chance, dass ein Ausholen eine Finte ist.", "Probabilité qu'un armement soit une feinte.", "Probabilité qu'un armement soit une feinte.", "Szansa, że zamach to zwód.", "Шанс, що замах виявиться фінтом.";
    ai_draw: "Draw time", "拔刀时间", "拔刀時間", "抜刀時間", "발도 시간",
        "Tiempo de desenvainado", "Время выхватывания", "Tempo de saque", "Χρόνος εξαγωγής",
        "Zugzeit", "Temps de dégainage", "Temps de dégainage", "Czas dobycia", "Час вихоплення";
    ai_draw_help: "Multiplies the time to draw the blade.", "拔刀所需时间的倍率。", "拔刀所需時間的倍率。", "剣を抜くのにかかる時間の倍率です。", "검을 뽑는 데 걸리는 시간의 배율입니다.",
        "Multiplica el tiempo en desenvainar la hoja.", "Умножает время выхватывания клинка.", "Multiplica o tempo para sacar a lâmina.", "Πολλαπλασιάζει τον χρόνο για να βγάλει τη λεπίδα.",
        "Vervielfacht die Zeit zum Ziehen der Klinge.", "Multiplie le temps pour dégainer la lame.", "Multiplie le temps pour dégainer la lame.", "Mnoży czas dobycia ostrza.", "Множить час вихоплення клинка.";
    save: "Save", "保存", "儲存", "保存", "저장",
        "Guardar", "Сохранить", "Salvar", "Αποθήκευση",
        "Speichern", "Enregistrer", "Enregistrer", "Zapisz", "Зберегти";
    save_pilot_hover: "Write these settings into the pilot's pilot.json", "将这些设置写入驾驶员的 pilot.json", "將這些設定寫入駕駛員的 pilot.json", "この設定をパイロットの pilot.json に書き込みます", "이 설정을 파일럿의 pilot.json에 씁니다",
        "Escribir estos ajustes en el pilot.json del piloto", "Записать эти настройки в pilot.json пилота", "Gravar estas configurações no pilot.json do piloto", "Εγγραφή αυτών των ρυθμίσεων στο pilot.json του πιλότου",
        "Diese Einstellungen in die pilot.json des Piloten schreiben", "Écrire ces réglages dans le pilot.json du pilote", "Écrire ces réglages dans le pilot.json du pilote", "Zapisz te ustawienia w pilot.json pilota", "Записати ці налаштування в pilot.json пілота";
    revert: "Revert", "还原", "還原", "元に戻す", "되돌리기",
        "Revertir", "Вернуть", "Reverter", "Αναίρεση",
        "Zurücknehmen", "Rétablir", "Rétablir", "Przywróć", "Повернути";
    revert_hover: "Go back to the saved settings", "恢复为已保存的设置", "回復為已儲存的設定", "保存済みの設定に戻します", "저장된 설정으로 되돌립니다",
        "Volver a los ajustes guardados", "Вернуться к сохранённым настройкам", "Voltar às configurações salvas", "Επιστροφή στις αποθηκευμένες ρυθμίσεις",
        "Zu den gespeicherten Einstellungen zurück", "Revenir aux réglages enregistrés", "Revenir aux réglages enregistrés", "Wróć do zapisanych ustawień", "Повернутися до збережених налаштувань";
    close_game_to_save: "Close the game to save.", "关闭游戏后才能保存。", "關閉遊戲後才能儲存。", "保存するにはゲームを閉じてください。", "저장하려면 게임을 닫으세요.",
        "Cierra el juego para guardar.", "Закройте игру, чтобы сохранить.", "Feche o jogo para salvar.", "Κλείστε το παιχνίδι για αποθήκευση.",
        "Schließe das Spiel, um zu speichern.", "Fermez le jeu pour enregistrer.", "Fermez le jeu pour enregistrer.", "Zamknij grę, aby zapisać.", "Закрийте гру, щоб зберегти.";
    not_saved_yet: "Not saved yet.", "尚未保存。", "尚未儲存。", "まだ保存していません。", "아직 저장하지 않았습니다.",
        "Aún sin guardar.", "Ещё не сохранено.", "Ainda não salvo.", "Δεν έχει αποθηκευτεί ακόμη.",
        "Noch nicht gespeichert.", "Pas encore enregistré.", "Pas encore enregistré.", "Jeszcze niezapisane.", "Ще не збережено.";

    // Portraits and the model preview.
    portrait_no_folder: "No folder yet. Tick this pilot once, then add portrait.png to it.", "还没有文件夹。先勾选一次此驾驶员，再把 portrait.png 放进去。", "還沒有資料夾。先勾選一次此駕駛員，再把 portrait.png 放進去。", "フォルダーがまだありません。一度チェックしてから portrait.png を入れてください。", "아직 폴더가 없습니다. 이 파일럿을 한 번 체크한 다음 portrait.png를 넣으세요.",
        "Aún no hay carpeta. Marca este piloto una vez y después añade portrait.png.", "Папки пока нет. Отметьте этого пилота один раз, затем добавьте в неё portrait.png.", "Ainda não há pasta. Marque este piloto uma vez e depois adicione portrait.png.", "Δεν υπάρχει φάκελος ακόμη. Επιλέξτε τον πιλότο μία φορά και προσθέστε το portrait.png.",
        "Noch kein Ordner. Hake diesen Piloten einmal an und lege dann portrait.png hinein.", "Pas encore de dossier. Cochez ce pilote une fois, puis ajoutez-y portrait.png.", "Pas encore de dossier. Cochez ce pilote une fois, puis ajoutez-y portrait.png.", "Nie ma jeszcze folderu. Zaznacz raz tego pilota, a potem dodaj do niego portrait.png.", "Теки ще немає. Позначте пілота один раз, а потім додайте в неї portrait.png.";
    portrait_missing: "No portrait.png in this pilot's folder.", "此驾驶员的文件夹中没有 portrait.png。", "此駕駛員的資料夾中沒有 portrait.png。", "このパイロットのフォルダーに portrait.png がありません。", "이 파일럿의 폴더에 portrait.png가 없습니다.",
        "No hay portrait.png en la carpeta de este piloto.", "В папке этого пилота нет portrait.png.", "Não há portrait.png na pasta deste piloto.", "Δεν υπάρχει portrait.png στον φάκελο αυτού του πιλότου.",
        "Keine portrait.png im Ordner dieses Piloten.", "Aucun portrait.png dans le dossier de ce pilote.", "Aucun portrait.png dans le dossier de ce pilote.", "W folderze tego pilota nie ma portrait.png.", "У теці цього пілота немає portrait.png.";
    portrait_unreadable: "Can't open portrait.png. Check that the file can be read.", "无法打开 portrait.png。请检查文件是否可读。", "無法開啟 portrait.png。請檢查檔案是否可讀取。", "portrait.png を開けません。ファイルが読めるか確認してください。", "portrait.png를 열 수 없습니다. 파일을 읽을 수 있는지 확인하세요.",
        "No se puede abrir portrait.png. Comprueba que el archivo se pueda leer.", "Не удаётся открыть portrait.png. Проверьте, что файл доступен для чтения.", "Não foi possível abrir portrait.png. Verifique se o arquivo pode ser lido.", "Δεν ανοίγει το portrait.png. Ελέγξτε ότι το αρχείο είναι αναγνώσιμο.",
        "portrait.png lässt sich nicht öffnen. Prüfe, ob die Datei lesbar ist.", "Impossible d'ouvrir portrait.png. Vérifiez que le fichier est lisible.", "Impossible d'ouvrir portrait.png. Vérifiez que le fichier est lisible.", "Nie można otworzyć portrait.png. Sprawdź, czy plik da się odczytać.", "Не вдається відкрити portrait.png. Перевірте, чи файл читається.";
    portrait_too_large: "portrait.png is too large. Use a PNG up to 2048 × 2048 pixels.", "portrait.png 过大。请使用不超过 2048 × 2048 像素的 PNG。", "portrait.png 過大。請使用不超過 2048 × 2048 像素的 PNG。", "portrait.png が大きすぎます。2048 × 2048 ピクセル以下のPNGを使ってください。", "portrait.png가 너무 큽니다. 최대 2048 × 2048 픽셀의 PNG를 사용하세요.",
        "portrait.png es demasiado grande. Usa un PNG de hasta 2048 × 2048 píxeles.", "portrait.png слишком большой. Используйте PNG не больше 2048 × 2048 пикселей.", "portrait.png é grande demais. Use um PNG de até 2048 × 2048 pixels.", "Το portrait.png είναι πολύ μεγάλο. Χρησιμοποιήστε PNG έως 2048 × 2048 εικονοστοιχεία.",
        "portrait.png ist zu groß. Verwende ein PNG bis 2048 × 2048 Pixel.", "portrait.png est trop grand. Utilisez un PNG de 2048 × 2048 pixels maximum.", "portrait.png est trop grand. Utilisez un PNG de 2048 × 2048 pixels maximum.", "portrait.png jest za duży. Użyj PNG do 2048 × 2048 pikseli.", "portrait.png завеликий. Використайте PNG до 2048 × 2048 пікселів.";
    portrait_invalid: "Can't read portrait.png. Replace it with a valid PNG.", "无法读取 portrait.png。请换成有效的 PNG。", "無法讀取 portrait.png。請換成有效的 PNG。", "portrait.png を読み込めません。正しいPNGに差し替えてください。", "portrait.png를 읽을 수 없습니다. 올바른 PNG로 교체하세요.",
        "No se puede leer portrait.png. Sustitúyelo por un PNG válido.", "Не удаётся прочитать portrait.png. Замените его корректным PNG.", "Não foi possível ler portrait.png. Substitua-o por um PNG válido.", "Δεν διαβάζεται το portrait.png. Αντικαταστήστε το με έγκυρο PNG.",
        "portrait.png lässt sich nicht lesen. Ersetze sie durch ein gültiges PNG.", "Impossible de lire portrait.png. Remplacez-le par un PNG valide.", "Impossible de lire portrait.png. Remplacez-le par un PNG valide.", "Nie można odczytać portrait.png. Zastąp go poprawnym PNG.", "Не вдається прочитати portrait.png. Замініть його коректним PNG.";
    model_unreadable: "the model could not be read", "无法读取模型", "無法讀取模型", "モデルを読み込めませんでした", "모델을 읽을 수 없습니다",
        "no se pudo leer el modelo", "не удалось прочитать модель", "não foi possível ler o modelo", "το μοντέλο δεν διαβάστηκε",
        "das Modell konnte nicht gelesen werden", "impossible de lire le modèle", "impossible de lire le modèle", "nie udało się odczytać modelu", "не вдалося прочитати модель";
    no_model_file: "No model file.", "没有模型文件。", "沒有模型檔案。", "モデルファイルがありません。", "모델 파일이 없습니다.",
        "No hay archivo de modelo.", "Нет файла модели.", "Não há arquivo de modelo.", "Δεν υπάρχει αρχείο μοντέλου.",
        "Keine Modelldatei.", "Aucun fichier de modèle.", "Aucun fichier de modèle.", "Brak pliku modelu.", "Немає файлу моделі.";
    loading: "Loading…", "加载中…", "載入中…", "読み込み中…", "불러오는 중…",
        "Cargando…", "Загрузка…", "Carregando…", "Φόρτωση…",
        "Lädt…", "Chargement…", "Chargement…", "Wczytywanie…", "Завантаження…";
    model_too_large: "the model is too large for the preview", "模型过大，无法预览", "模型過大，無法預覽", "モデルが大きすぎてプレビューできません", "모델이 너무 커서 미리 볼 수 없습니다",
        "el modelo es demasiado grande para la vista previa", "модель слишком велика для просмотра", "o modelo é grande demais para a pré-visualização", "το μοντέλο είναι πολύ μεγάλο για προεπισκόπηση",
        "das Modell ist zu groß für die Vorschau", "le modèle est trop grand pour l'aperçu", "le modèle est trop grand pour l'aperçu", "model jest za duży do podglądu", "модель завелика для перегляду";
    model_damaged: "the model file is damaged", "模型文件已损坏", "模型檔案已損毀", "モデルファイルが壊れています", "모델 파일이 손상되었습니다",
        "el archivo del modelo está dañado", "файл модели повреждён", "o arquivo do modelo está danificado", "το αρχείο του μοντέλου είναι κατεστραμμένο",
        "die Modelldatei ist beschädigt", "le fichier du modèle est endommagé", "le fichier du modèle est endommagé", "plik modelu jest uszkodzony", "файл моделі пошкоджено";
    not_glb: "this is not a .glb model file", "这不是 .glb 模型文件", "這不是 .glb 模型檔案", ".glb のモデルファイルではありません", ".glb 모델 파일이 아닙니다",
        "no es un archivo de modelo .glb", "это не файл модели .glb", "este não é um arquivo de modelo .glb", "δεν είναι αρχείο μοντέλου .glb",
        "das ist keine .glb-Modelldatei", "ce n'est pas un fichier de modèle .glb", "ce n'est pas un fichier de modèle .glb", "to nie jest plik modelu .glb", "це не файл моделі .glb";
    model_files_too_large: "the model is over 64 MiB with its files", "模型及其文件超过 64 MiB", "模型及其檔案超過 64 MiB", "モデルとそのファイルの合計が 64 MiB を超えています", "모델과 그 파일이 64 MiB를 넘습니다",
        "el modelo pesa más de 64 MiB con sus archivos", "модель вместе с файлами больше 64 МиБ", "o modelo passa de 64 MiB com os arquivos", "το μοντέλο ξεπερνά τα 64 MiB με τα αρχεία του",
        "das Modell ist mit seinen Dateien über 64 MiB groß", "le modèle dépasse 64 Mio avec ses fichiers", "le modèle dépasse 64 Mio avec ses fichiers", "model wraz z plikami przekracza 64 MiB", "модель разом із файлами більша за 64 МіБ";
    model_texture_kind: "a texture is neither PNG nor JPEG", "有贴图既不是 PNG 也不是 JPEG", "有貼圖既不是 PNG 也不是 JPEG", "PNG でも JPEG でもないテクスチャがあります", "PNG도 JPEG도 아닌 텍스처가 있습니다",
        "una textura no es PNG ni JPEG", "текстура не в формате PNG или JPEG", "uma textura não é PNG nem JPEG", "μια υφή δεν είναι ούτε PNG ούτε JPEG",
        "eine Textur ist weder PNG noch JPEG", "une texture n'est ni PNG ni JPEG", "une texture n'est ni PNG ni JPEG", "tekstura nie jest w formacie PNG ani JPEG", "текстура не у форматі PNG чи JPEG";
    model_bad_number: "the model has a value that is not a number", "模型中有无效的数值", "模型中有無效的數值", "モデルに数値でない値があります", "모델에 숫자가 아닌 값이 있습니다",
        "el modelo tiene un valor que no es un número", "в модели есть значение, не являющееся числом", "o modelo tem um valor que não é número", "το μοντέλο έχει μια τιμή που δεν είναι αριθμός",
        "das Modell enthält einen Wert, der keine Zahl ist", "le modèle contient une valeur qui n'est pas un nombre", "le modèle contient une valeur qui n'est pas un nombre", "model zawiera wartość, która nie jest liczbą", "модель містить значення, яке не є числом";
    scene_too_big: "the converted model would be over 64 MiB; use one with fewer triangles or textures", "转换后的模型将超过 64 MiB，请使用三角形或贴图更少的模型", "轉換後的模型將超過 64 MiB，請使用三角形或貼圖較少的模型", "変換後のモデルが 64 MiB を超えます。三角形やテクスチャの少ないモデルを使ってください", "변환한 모델이 64 MiB를 넘습니다. 삼각형이나 텍스처가 적은 모델을 사용하세요",
        "el modelo convertido pasaría de 64 MiB; usa uno con menos triángulos o texturas", "преобразованная модель превысит 64 МиБ; возьмите модель с меньшим числом треугольников или текстур", "o modelo convertido passaria de 64 MiB; use um com menos triângulos ou texturas", "το μετατραπέν μοντέλο θα ξεπερνούσε τα 64 MiB· χρησιμοποιήστε ένα με λιγότερα τρίγωνα ή υφές",
        "das konvertierte Modell wäre über 64 MiB; nimm eines mit weniger Dreiecken oder Texturen", "le modèle converti dépasserait 64 Mio ; prenez-en un avec moins de triangles ou de textures", "le modèle converti dépasserait 64 Mio ; prenez-en un avec moins de triangles ou de textures", "przekonwertowany model przekroczyłby 64 MiB; użyj takiego z mniejszą liczbą trójkątów lub tekstur", "перетворена модель перевищить 64 МіБ; візьміть модель із меншою кількістю трикутників чи текстур";
    not_a_scene: "this is not a Godot text scene", "这不是 Godot 文本场景", "這不是 Godot 文字場景", "Godot のテキストシーンではありません", "Godot 텍스트 장면이 아닙니다",
        "esto no es una escena de texto de Godot", "это не текстовая сцена Godot", "isto não é uma cena de texto do Godot", "αυτό δεν είναι σκηνή κειμένου του Godot",
        "das ist keine Godot-Textszene", "ce n'est pas une scène texte Godot", "ce n'est pas une scène texte Godot", "to nie jest tekstowa scena Godot", "це не текстова сцена Godot";
    scene_needs_files: "the scene refers to other files; pick one that holds its meshes itself", "该场景引用了其他文件，请选择网格内置的场景", "該場景參照了其他檔案，請選擇網格內建的場景", "このシーンは他のファイルを参照しています。メッシュを内蔵したシーンを選んでください", "이 장면은 다른 파일을 참조합니다. 메시가 안에 들어 있는 장면을 고르세요",
        "la escena hace referencia a otros archivos; elige una que contenga sus propias mallas", "сцена ссылается на другие файлы; выберите ту, где сетки хранятся внутри", "a cena referencia outros arquivos; escolha uma que contenha as próprias malhas", "η σκηνή αναφέρεται σε άλλα αρχεία· διαλέξτε μία που περιέχει η ίδια τα πλέγματά της",
        "die Szene verweist auf andere Dateien; wähle eine, die ihre Meshes selbst enthält", "la scène fait référence à d'autres fichiers ; choisissez-en une qui contient ses maillages", "la scène fait référence à d'autres fichiers ; choisissez-en une qui contient ses maillages", "scena odwołuje się do innych plików; wybierz taką, która sama zawiera siatki", "сцена посилається на інші файли; виберіть ту, що містить свої сітки сама";
    choose_model: "Choose a model", "选择模型", "選擇模型", "モデルを選択", "모델 선택",
        "Elegir un modelo", "Выбор модели", "Escolher um modelo", "Επιλογή μοντέλου",
        "Modell wählen", "Choisir un modèle", "Choisir un modèle", "Wybierz model", "Вибір моделі";
    model_filter: "Models", "模型", "模型", "モデル", "모델",
        "Modelos", "Модели", "Modelos", "Μοντέλα",
        "Modelle", "Modèles", "Modèles", "Modele", "Моделі";
    model_row: "Model", "模型", "模型", "モデル", "모델",
        "Modelo", "Модель", "Modelo", "Μοντέλο",
        "Modell", "Modèle", "Modèle", "Model", "Модель";
    projectile_model_help: "What is drawn for each shot. A .glb or .gltf is converted, so you don't need Godot.", "每发弹体显示的模型。.glb 和 .gltf 会自动转换，无需 Godot。", "每發彈體顯示的模型。.glb 與 .gltf 會自動轉換，不需要 Godot。", "弾として表示するモデルです。.glb と .gltf は自動で変換するので Godot は不要です。", "발사체로 표시할 모델입니다. .glb와 .gltf는 자동으로 변환되므로 Godot이 필요 없습니다.",
        "Lo que se dibuja en cada disparo. Un .glb o .gltf se convierte, así que no necesitas Godot.", "Что рисуется для каждого выстрела. .glb и .gltf преобразуются, так что Godot не нужен.", "O que é desenhado a cada tiro. Um .glb ou .gltf é convertido, então você não precisa do Godot.", "Αυτό που σχεδιάζεται για κάθε βολή. Ένα .glb ή .gltf μετατρέπεται, οπότε δεν χρειάζεστε το Godot.",
        "Was für jeden Schuss gezeichnet wird. Eine .glb oder .gltf wird konvertiert, du brauchst also kein Godot.", "Ce qui est dessiné à chaque tir. Un .glb ou .gltf est converti, Godot n'est donc pas nécessaire.", "Ce qui est dessiné à chaque tir. Un .glb ou .gltf est converti, Godot n'est donc pas nécessaire.", "To, co rysuje się przy każdym strzale. Plik .glb lub .gltf zostanie przekonwertowany, więc nie potrzebujesz Godota.", "Те, що малюється для кожного пострілу. .glb або .gltf перетворюється, тож Godot не потрібен.";
    rack_model_help: "The rack on the shoulder. Name objects Missile1, Missile2 and so on to have each leave from its own place.", "肩上的导弹架。将物体命名为 Missile1、Missile2 等，各枚导弹即从各自位置发射。", "肩上的飛彈架。將物件命名為 Missile1、Missile2 等，各枚飛彈即從各自位置發射。", "肩のラックです。オブジェクトを Missile1、Missile2 のように名付けると、それぞれの位置から発射します。", "어깨의 랙입니다. 객체 이름을 Missile1, Missile2처럼 지으면 각 미사일이 제자리에서 발사됩니다.",
        "El contenedor del hombro. Nombra objetos Missile1, Missile2, etc. para que cada uno salga de su propio sitio.", "Пусковая на плече. Назовите объекты Missile1, Missile2 и так далее, чтобы каждая ракета стартовала со своего места.", "O lançador no ombro. Nomeie objetos Missile1, Missile2 e assim por diante para cada um sair do próprio lugar.", "Η βάση στον ώμο. Ονομάστε αντικείμενα Missile1, Missile2 κ.ο.κ. ώστε το καθένα να φεύγει από τη δική του θέση.",
        "Das Gestell an der Schulter. Benenne Objekte Missile1, Missile2 usw., damit jedes von seinem eigenen Platz startet.", "Le rack sur l'épaule. Nommez des objets Missile1, Missile2, etc. pour que chacun parte de sa propre place.", "Le rack sur l'épaule. Nommez des objets Missile1, Missile2, etc. pour que chacun parte de sa propre place.", "Zasobnik na ramieniu. Nazwij obiekty Missile1, Missile2 itd., aby każdy odlatywał z własnego miejsca.", "Пускова на плечі. Назвіть об'єкти Missile1, Missile2 тощо, щоб кожна ракета стартувала зі свого місця.";
    model_scale_label: "Model size", "模型大小", "模型大小", "モデルの大きさ", "모델 크기",
        "Tamaño del modelo", "Размер модели", "Tamanho do modelo", "Μέγεθος μοντέλου",
        "Modellgröße", "Taille du modèle", "Taille du modèle", "Rozmiar modelu", "Розмір моделі";
    model_scale_help: "How large the projectile's model is drawn: 1 is its own size.", "弹体模型的显示倍率：1 为原始大小。", "彈體模型的顯示倍率：1 為原始大小。", "弾のモデルの表示倍率です。1 が元の大きさです。", "발사체 모델의 표시 배율입니다. 1이 원래 크기입니다.",
        "Con qué tamaño se dibuja el modelo del proyectil: 1 es su tamaño original.", "Насколько крупно рисуется модель снаряда: 1 — её собственный размер.", "O tamanho em que o modelo do projétil é desenhado: 1 é o tamanho original.", "Πόσο μεγάλο σχεδιάζεται το μοντέλο του βλήματος: το 1 είναι το δικό του μέγεθος.",
        "Wie groß das Projektilmodell gezeichnet wird: 1 ist seine eigene Größe.", "La taille d'affichage du modèle du projectile : 1 est sa taille d'origine.", "La taille d'affichage du modèle du projectile : 1 est sa taille d'origine.", "Jak duży rysowany jest model pocisku: 1 to jego własny rozmiar.", "Наскільки великою малюється модель снаряда: 1 — її власний розмір.";
    nose_label: "Model's nose points", "模型头部朝向", "模型頭部朝向", "モデルの先端の向き", "모델 앞부분 방향",
        "Dirección del morro del modelo", "Куда смотрит нос модели", "Para onde aponta o nariz do modelo", "Κατεύθυνση μύτης μοντέλου",
        "Ausrichtung der Modellnase", "Orientation du nez du modèle", "Orientation du nez du modèle", "Kierunek nosa modelu", "Куди дивиться ніс моделі";
    nose_help: "Where the front of the model points in its file. The model is turned so that it flies nose first. Can be changed until you save.", "模型文件中头部所指的方向。模型会被旋转，使头部朝前飞行。保存前可更改。", "模型檔案中頭部所指的方向。模型會被旋轉，使頭部朝前飛行。儲存前可變更。", "ファイル内でモデルの先端が向いている方向です。先端が前になるように回転します。保存するまで変更できます。", "파일에서 모델 앞부분이 향하는 방향입니다. 앞부분이 앞을 향하도록 회전합니다. 저장하기 전까지 바꿀 수 있습니다.",
        "Hacia dónde apunta la parte delantera del modelo en su archivo. El modelo se gira para volar con el morro por delante. Se puede cambiar hasta que guardes.", "Куда направлена передняя часть модели в файле. Модель разворачивается, чтобы лететь носом вперёд. Можно менять до сохранения.", "Para onde aponta a frente do modelo no arquivo. O modelo é girado para voar de nariz. Pode ser mudado até você salvar.", "Προς τα πού δείχνει το μπροστινό μέρος του μοντέλου στο αρχείο του. Το μοντέλο στρέφεται ώστε να πετά με τη μύτη μπροστά. Αλλάζει ώσπου να αποθηκεύσετε.",
        "Wohin die Vorderseite des Modells in seiner Datei zeigt. Das Modell wird gedreht, sodass es mit der Nase voran fliegt. Änderbar bis zum Speichern.", "La direction de l'avant du modèle dans son fichier. Le modèle est tourné pour voler le nez en avant. Modifiable jusqu'à l'enregistrement.", "La direction de l'avant du modèle dans son fichier. Le modèle est tourné pour voler le nez en avant. Modifiable jusqu'à l'enregistrement.", "Dokąd w pliku skierowany jest przód modelu. Model zostanie obrócony, by leciał nosem do przodu. Można zmieniać do zapisania.", "Куди спрямована передня частина моделі у файлі. Модель повертається, щоб летіти носом уперед. Можна змінювати до збереження.";
    nose_forward: "Forward (-Z)", "前 (-Z)", "前 (-Z)", "前 (-Z)", "앞 (-Z)",
        "Delante (-Z)", "Вперёд (-Z)", "Frente (-Z)", "Εμπρός (-Z)",
        "Vorwärts (-Z)", "Avant (-Z)", "Avant (-Z)", "Przód (-Z)", "Уперед (-Z)";
    nose_back: "Back (+Z)", "后 (+Z)", "後 (+Z)", "後ろ (+Z)", "뒤 (+Z)",
        "Atrás (+Z)", "Назад (+Z)", "Trás (+Z)", "Πίσω (+Z)",
        "Hinten (+Z)", "Arrière (+Z)", "Arrière (+Z)", "Tył (+Z)", "Назад (+Z)";
    nose_right: "Right (+X)", "右 (+X)", "右 (+X)", "右 (+X)", "오른쪽 (+X)",
        "Derecha (+X)", "Вправо (+X)", "Direita (+X)", "Δεξιά (+X)",
        "Rechts (+X)", "Droite (+X)", "Droite (+X)", "Prawo (+X)", "Праворуч (+X)";
    nose_left: "Left (-X)", "左 (-X)", "左 (-X)", "左 (-X)", "왼쪽 (-X)",
        "Izquierda (-X)", "Влево (-X)", "Esquerda (-X)", "Αριστερά (-X)",
        "Links (-X)", "Gauche (-X)", "Gauche (-X)", "Lewo (-X)", "Ліворуч (-X)";
    nose_up: "Up (+Y)", "上 (+Y)", "上 (+Y)", "上 (+Y)", "위 (+Y)",
        "Arriba (+Y)", "Вверх (+Y)", "Cima (+Y)", "Πάνω (+Y)",
        "Oben (+Y)", "Haut (+Y)", "Haut (+Y)", "Góra (+Y)", "Угору (+Y)";
    nose_down: "Down (-Y)", "下 (-Y)", "下 (-Y)", "下 (-Y)", "아래 (-Y)",
        "Abajo (-Y)", "Вниз (-Y)", "Baixo (-Y)", "Κάτω (-Y)",
        "Unten (-Y)", "Bas (-Y)", "Bas (-Y)", "Dół (-Y)", "Униз (-Y)";
    no_model: "None", "无", "無", "なし", "없음",
        "Ninguno", "Нет", "Nenhum", "Κανένα",
        "Keines", "Aucun", "Aucun", "Brak", "Немає";
    model_no_scene: "the file has no model in it", "文件中没有模型", "檔案中沒有模型", "ファイルにモデルが入っていません", "파일에 모델이 없습니다",
        "el archivo no contiene ningún modelo", "в файле нет модели", "o arquivo não contém nenhum modelo", "το αρχείο δεν περιέχει μοντέλο",
        "die Datei enthält kein Modell", "le fichier ne contient aucun modèle", "le fichier ne contient aucun modèle", "plik nie zawiera modelu", "у файлі немає моделі";
    model_bad_triangle: "the model has a triangle that points outside it", "模型中有三角形引用了超出范围的顶点", "模型中有三角形參照了超出範圍的頂點", "モデルに範囲外を参照する三角形があります", "모델에 범위를 벗어난 정점을 참조하는 삼각형이 있습니다",
        "el modelo tiene un triángulo que apunta fuera de él", "в модели есть треугольник, ссылающийся за её пределы", "o modelo tem um triângulo que aponta para fora dele", "το μοντέλο έχει τρίγωνο που δείχνει εκτός του",
        "das Modell hat ein Dreieck, das nach außen verweist", "le modèle a un triangle qui pointe en dehors de lui", "le modèle a un triangle qui pointe en dehors de lui", "model ma trójkąt wskazujący poza siebie", "у моделі є трикутник, що посилається за її межі";
    model_no_triangles: "the model has no triangles", "模型中没有三角形", "模型中沒有三角形", "モデルに三角形がありません", "모델에 삼각형이 없습니다",
        "el modelo no tiene triángulos", "в модели нет треугольников", "o modelo não tem triângulos", "το μοντέλο δεν έχει τρίγωνα",
        "das Modell hat keine Dreiecke", "le modèle n'a pas de triangles", "le modèle n'a pas de triangles", "model nie ma trójkątów", "у моделі немає трикутників";

    // The mod editor.
    preview_model: "Preview model", "预览模型", "預覽模型", "モデルをプレビュー", "모델 미리 보기",
        "Ver modelo", "Просмотр модели", "Ver modelo", "Προεπισκόπηση μοντέλου",
        "Modellvorschau", "Aperçu du modèle", "Aperçu du modèle", "Podgląd modelu", "Перегляд моделі";
    preview_glb_only: "Preview reads .glb models only.", "只能预览 .glb 模型。", "只能預覽 .glb 模型。", "プレビューできるのは .glb モデルだけです。", "미리 보기는 .glb 모델만 읽습니다.",
        "La vista previa solo lee modelos .glb.", "Предпросмотр читает только модели .glb.", "A prévia só lê modelos .glb.", "Η προεπισκόπηση διαβάζει μόνο μοντέλα .glb.",
        "Die Vorschau liest nur .glb-Modelle.", "L'aperçu ne lit que les modèles .glb.", "L'aperçu ne lit que les modèles .glb.", "Podgląd czyta tylko modele .glb.", "Попередній перегляд читає лише моделі .glb.";
    adjust_in_3d: "Adjust in 3D", "在 3D 中调整", "在 3D 中調整", "3D で調整", "3D로 조정",
        "Ajustar en 3D", "Настроить в 3D", "Ajustar em 3D", "Ρύθμιση σε 3D",
        "In 3D anpassen", "Ajuster en 3D", "Ajuster en 3D", "Dostosuj w 3D", "Налаштувати в 3D";
    adjust_in_3d_help: "Open the model preview and drag the colored arrows to place the alternate fire point.", "打开模型预览，拖动彩色箭头放置副武器发射点。", "開啟模型預覽，拖曳彩色箭頭放置副武器發射點。", "モデルプレビューを開き、色付きの矢印をドラッグして副兵装の発射点を置きます。", "모델 미리 보기를 열고 색깔 있는 화살표를 끌어 보조 사격 지점을 배치합니다.",
        "Abre la vista previa y arrastra las flechas de colores para colocar el punto de disparo alternativo.", "Откройте просмотр модели и перетащите цветные стрелки, чтобы задать точку альтернативного огня.", "Abra a pré-visualização e arraste as setas coloridas para posicionar o ponto de disparo alternativo.", "Ανοίξτε την προεπισκόπηση και σύρετε τα χρωματιστά βέλη για να ορίσετε το σημείο εναλλακτικής βολής.",
        "Öffne die Modellvorschau und ziehe die farbigen Pfeile, um den Punkt für das Alternativfeuer zu setzen.", "Ouvrez l'aperçu et faites glisser les flèches colorées pour placer le point de tir alternatif.", "Ouvrez l'aperçu et faites glisser les flèches colorées pour placer le point de tir alternatif.", "Otwórz podgląd modelu i przeciągnij kolorowe strzałki, by ustawić punkt ognia alternatywnego.", "Відкрийте перегляд моделі й перетягніть кольорові стрілки, щоб задати точку альтернативного вогню.";
    tool_move: "Move", "移动", "移動", "移動", "이동",
        "Mover", "Переместить", "Mover", "Μετακίνηση",
        "Verschieben", "Déplacer", "Déplacer", "Przesuń", "Перемістити";
    tool_rotate: "Rotate", "旋转", "旋轉", "回転", "회전",
        "Girar", "Повернуть", "Girar", "Περιστροφή",
        "Drehen", "Pivoter", "Pivoter", "Obróć", "Повернути";
    tool_scale: "Scale", "缩放", "縮放", "拡大縮小", "크기 조절",
        "Escalar", "Масштаб", "Redimensionar", "Κλίμακα",
        "Skalieren", "Redimensionner", "Redimensionner", "Skaluj", "Масштаб";
    tool_move_help: "Drag a colored arrow to move along one axis.", "拖动彩色箭头沿单个轴移动。", "拖曳彩色箭頭沿單一軸移動。", "色付きの矢印をドラッグして1つの軸に沿って移動します。", "색깔 있는 화살표를 끌어 한 축을 따라 이동합니다.",
        "Arrastra una flecha de color para mover a lo largo de un eje.", "Тяните цветную стрелку, чтобы двигать вдоль одной оси.", "Arraste uma seta colorida para mover ao longo de um eixo.", "Σύρετε ένα χρωματιστό βέλος για μετακίνηση κατά μήκος ενός άξονα.",
        "Farbigen Pfeil ziehen, um entlang einer Achse zu verschieben.", "Faites glisser une flèche colorée pour déplacer le long d'un axe.", "Faites glisser une flèche colorée pour déplacer le long d'un axe.", "Przeciągnij kolorową strzałkę, aby przesunąć wzdłuż jednej osi.", "Тягніть кольорову стрілку, щоб рухати вздовж однієї осі.";
    tool_rotate_help: "Drag a colored ring to rotate around one axis.", "拖动彩色圆环绕单个轴旋转。", "拖曳彩色圓環繞單一軸旋轉。", "色付きのリングをドラッグして1つの軸を中心に回転します。", "색깔 있는 고리를 끌어 한 축을 중심으로 회전합니다.",
        "Arrastra un anillo de color para girar alrededor de un eje.", "Тяните цветное кольцо, чтобы поворачивать вокруг одной оси.", "Arraste um anel colorido para girar em torno de um eixo.", "Σύρετε έναν χρωματιστό δακτύλιο για περιστροφή γύρω από έναν άξονα.",
        "Farbigen Ring ziehen, um um eine Achse zu drehen.", "Faites glisser un anneau coloré pour pivoter autour d'un axe.", "Faites glisser un anneau coloré pour pivoter autour d'un axe.", "Przeciągnij kolorowy pierścień, aby obrócić wokół jednej osi.", "Тягніть кольорове кільце, щоб обертати навколо однієї осі.";
    tool_scale_help: "Drag the square to resize evenly.", "拖动方块等比缩放。", "拖曳方塊等比縮放。", "四角をドラッグして均等に拡大縮小します。", "사각형을 끌어 고르게 크기를 조절합니다.",
        "Arrastra el cuadrado para cambiar el tamaño de manera uniforme.", "Тяните квадрат, чтобы равномерно изменить размер.", "Arraste o quadrado para redimensionar por igual.", "Σύρετε το τετράγωνο για ομοιόμορφη αλλαγή μεγέθους.",
        "Quadrat ziehen, um gleichmäßig zu skalieren.", "Faites glisser le carré pour redimensionner uniformément.", "Faites glisser le carré pour redimensionner uniformément.", "Przeciągnij kwadrat, aby równomiernie zmienić rozmiar.", "Тягніть квадрат, щоб рівномірно змінити розмір.";
    tool_view_controls: "drag elsewhere to turn the view · right-drag to pan · scroll to zoom", "拖动其他位置转动视角 · 右键拖动平移 · 滚轮缩放", "拖曳其他位置轉動視角 · 右鍵拖曳平移 · 滾輪縮放", "他をドラッグで視点を回す · 右ドラッグで視点を移動 · スクロールでズーム", "다른 곳을 끌어 시점 돌리기 · 오른쪽 끌기로 시점 이동 · 스크롤로 확대/축소",
        "arrastra en otro sitio para girar la vista · clic derecho y arrastrar para desplazar · rueda para zoom", "тяните в другом месте, чтобы повернуть вид · правая кнопка — сдвиг · колесо — масштаб", "arraste em outro lugar para girar a vista · botão direito para deslocar · role para zoom", "σύρετε αλλού για στροφή της προβολής · δεξί σύρσιμο για μετατόπιση · κύλιση για ζουμ",
        "anderswo ziehen, um die Ansicht zu drehen · rechts ziehen zum Schwenken · scrollen zum Zoomen", "ailleurs pour tourner la vue · clic droit pour décaler · molette pour zoomer", "ailleurs pour tourner la vue · clic droit pour décaler · molette pour zoomer", "przeciągnij gdzie indziej, aby obrócić widok · prawym przyciskiem przesuwaj · kółkiem przybliżaj", "тягніть деінде, щоб повернути вид · права кнопка — зсув · коліщатко — масштаб";
    pylon_card: "Back pylon", "背部挂架", "背部掛架", "背部パイロン", "후방 파일런",
        "Pilón trasero", "Задний пилон", "Pilone traseiro", "Πίσω πυλώνας",
        "Rückenpylon", "Pylône arrière", "Pylône arrière", "Tylny pylon", "Задній пілон";
    pylon_switch: "Can ride a back pylon", "可挂载在背部挂架上", "可掛載在背部掛架上", "背部パイロンに装備可能", "후방 파일런에 장착 가능",
        "Puede ir en un pilón trasero", "Можно ставить на задний пилон", "Pode ir num pilone traseiro", "Μπορεί να μπει σε πίσω πυλώνα",
        "Kann auf einen Rückenpylon", "Peut aller sur un pylône arrière", "Peut aller sur un pylône arrière", "Może trafić na tylny pylon", "Можна ставити на задній пілон";
    pylon_switch_help: "The hangar offers this gun on each back pylon, after the AC Type 87-P.", "机库会在每个背部挂架上提供这把枪，排在 AC 87-P 之后。", "機庫會在每個背部掛架上提供這把槍，排在 AC 87-P 之後。", "ハンガーの左右の背部パイロンで、AC 87式-P の次にこの銃を選べます。", "격납고의 각 후방 파일런에서 AC 87식-P 다음에 이 총을 선택할 수 있습니다.",
        "El hangar ofrece esta arma en cada pilón trasero, después del AC Type 87-P.", "Ангар предлагает это оружие на каждом заднем пилоне после AC Type 87-P.", "O hangar oferece esta arma em cada pilone traseiro, depois do AC Type 87-P.", "Το υπόστεγο προσφέρει αυτό το όπλο σε κάθε πίσω πυλώνα, μετά το AC Type 87-P.",
        "Der Hangar bietet diese Waffe auf jedem Rückenpylon an, nach der AC Type 87-P.", "Le hangar propose cette arme sur chaque pylône arrière, après l'AC Type 87-P.", "Le hangar propose cette arme sur chaque pylône arrière, après l'AC Type 87-P.", "Hangar proponuje tę broń na każdym tylnym pylonie, po AC Type 87-P.", "Ангар пропонує цю зброю на кожному задньому пілоні після AC Type 87-P.";
    pylon_offset: "Offset", "位置偏移", "位置偏移", "位置のずれ", "위치 오프셋",
        "Desplazamiento", "Смещение", "Deslocamento", "Μετατόπιση",
        "Versatz", "Décalage", "Décalage", "Przesunięcie", "Зсув";
    pylon_offset_help: "Moves the gun from where the Type 87 sits on the pylon, in the model's own units.", "以模型自身的单位，把枪从 87 式在挂架上的位置移开。", "以模型自身的單位，把槍從 87 式在掛架上的位置移開。", "パイロン上の87式の位置から銃をずらします。単位はモデル自身のものです。", "파일런에서 87식이 놓이는 위치로부터 총을 옮깁니다. 단위는 모델 자체 단위입니다.",
        "Mueve el arma desde donde queda el Type 87 en el pilón, en unidades del propio modelo.", "Сдвигает оружие от положения Type 87 на пилоне, в единицах самой модели.", "Move a arma a partir de onde o Type 87 fica no pilone, nas unidades do próprio modelo.", "Μετακινεί το όπλο από τη θέση του Type 87 στον πυλώνα, στις μονάδες του μοντέλου.",
        "Verschiebt die Waffe von der Position der Type 87 am Pylon, in Einheiten des Modells.", "Déplace l'arme depuis la position du Type 87 sur le pylône, dans les unités du modèle.", "Déplace l'arme depuis la position du Type 87 sur le pylône, dans les unités du modèle.", "Przesuwa broń względem miejsca Type 87 na pylonie, w jednostkach modelu.", "Зсуває зброю від місця Type 87 на пілоні, в одиницях самої моделі.";
    pylon_rot: "Rotation", "旋转", "旋轉", "回転", "회전",
        "Rotación", "Поворот", "Rotação", "Περιστροφή",
        "Drehung", "Rotation", "Rotation", "Obrót", "Поворот";
    pylon_rot_help: "Turns the gun on the pylon, in degrees about x, y and z.", "在挂架上旋转枪，单位为度，分别绕 x、y、z 轴。", "在掛架上旋轉槍，單位為度，分別繞 x、y、z 軸。", "パイロン上で銃を回転します（x、y、z 軸、度）。", "파일런에서 총을 x, y, z 축 기준으로 돌립니다(도).",
        "Gira el arma en el pilón, en grados sobre x, y y z.", "Поворачивает оружие на пилоне, в градусах вокруг x, y и z.", "Gira a arma no pilone, em graus em torno de x, y e z.", "Στρέφει το όπλο στον πυλώνα, σε μοίρες γύρω από τους x, y και z.",
        "Dreht die Waffe am Pylon, in Grad um x, y und z.", "Tourne l'arme sur le pylône, en degrés autour de x, y et z.", "Tourne l'arme sur le pylône, en degrés autour de x, y et z.", "Obraca broń na pylonie, w stopniach wokół x, y i z.", "Повертає зброю на пілоні, у градусах навколо x, y та z.";
    pylon_scale: "Scale", "缩放", "縮放", "拡大率", "크기",
        "Escala", "Масштаб", "Escala", "Κλίμακα",
        "Skalierung", "Échelle", "Échelle", "Skala", "Масштаб";
    pylon_scale_help: "Times the model's size on the pylon.", "模型在挂架上的尺寸倍数。", "模型在掛架上的尺寸倍數。", "パイロン上でのモデルの大きさの倍率です。", "파일런에서의 모델 크기 배율입니다.",
        "Multiplica el tamaño del modelo en el pilón.", "Множитель размера модели на пилоне.", "Multiplicador do tamanho do modelo no pilone.", "Πολλαπλασιαστής του μεγέθους του μοντέλου στον πυλώνα.",
        "Vielfaches der Modellgröße am Pylon.", "Multiplicateur de la taille du modèle sur le pylône.", "Multiplicateur de la taille du modèle sur le pylône.", "Mnożnik rozmiaru modelu na pylonie.", "Множник розміру моделі на пілоні.";
    pylon_adjust_help: "Open the model preview with the gun against the pylon, and drag the colored arrows to move it.", "打开模型预览查看枪与挂架的位置，拖动彩色箭头移动枪。", "開啟模型預覽查看槍與掛架的位置，拖曳彩色箭頭移動槍。", "パイロンに付けた状態でモデルプレビューを開き、色付きの矢印をドラッグして銃を動かします。", "파일런에 붙인 모습으로 모델 미리 보기를 열고, 색깔 있는 화살표를 끌어 총을 옮깁니다.",
        "Abre la vista del modelo con el arma junto al pilón y arrastra las flechas de colores para moverla.", "Откройте предпросмотр с оружием у пилона и тяните цветные стрелки, чтобы двигать его.", "Abra a prévia do modelo com a arma no pilone e arraste as setas coloridas para movê-la.", "Ανοίξτε την προεπισκόπηση με το όπλο στον πυλώνα και σύρετε τα χρωματιστά βέλη για να το μετακινήσετε.",
        "Öffne die Modellvorschau mit der Waffe am Pylon und ziehe die farbigen Pfeile, um sie zu verschieben.", "Ouvrez l'aperçu avec l'arme contre le pylône et faites glisser les flèches colorées pour la déplacer.", "Ouvrez l'aperçu avec l'arme contre le pylône et faites glisser les flèches colorées pour la déplacer.", "Otwórz podgląd modelu z bronią przy pylonie i przeciągaj kolorowe strzałki, aby ją przesunąć.", "Відкрийте перегляд моделі зі зброєю біля пілона й тягніть кольорові стрілки, щоб рухати її.";
    pylon_needs_kit: "Needs the pylon model from the modding kit in the game folder.", "需要游戏文件夹中模组工具包里的挂架模型。", "需要遊戲資料夾中模組工具包裡的掛架模型。", "ゲームフォルダーの MOD キットにあるパイロンのモデルが必要です。", "게임 폴더의 모딩 키트에 있는 파일런 모델이 필요합니다.",
        "Necesita el modelo del pilón del kit de modding en la carpeta del juego.", "Нужна модель пилона из набора моддинга в папке игры.", "Precisa do modelo do pilone do kit de modding na pasta do jogo.", "Χρειάζεται το μοντέλο του πυλώνα από το modding kit στον φάκελο του παιχνιδιού.",
        "Benötigt das Pylonmodell aus dem Modding-Kit im Spielordner.", "Nécessite le modèle de pylône du kit de modding dans le dossier du jeu.", "Nécessite le modèle de pylône du kit de modding dans le dossier du jeu.", "Wymaga modelu pylonu z zestawu moderskiego w folderze gry.", "Потрібна модель пілона з набору моддингу в теці гри.";
    pylon_approximate: "This placement is approximate. Check it in the game.", "此摆放位置仅为近似，请在游戏中确认。", "此擺放位置僅為近似，請在遊戲中確認。", "この配置は目安です。ゲーム内で確認してください。", "이 배치는 근사치입니다. 게임에서 확인하세요.",
        "Esta colocación es aproximada. Compruébala en el juego.", "Это расположение приблизительное. Проверьте в игре.", "Este posicionamento é aproximado. Confira no jogo.", "Η τοποθέτηση είναι κατά προσέγγιση. Ελέγξτε τη στο παιχνίδι.",
        "Diese Platzierung ist nur ungefähr. Prüfe sie im Spiel.", "Ce placement est approximatif. Vérifiez-le en jeu.", "Ce placement est approximatif. Vérifiez-le en jeu.", "To ustawienie jest przybliżone. Sprawdź je w grze.", "Це розташування приблизне. Перевірте його у грі.";
    pylon_pivots_unreadable: "the kit's pylon pivots could not be read", "无法读取工具包中的挂架枢轴数据", "無法讀取工具包中的掛架樞軸資料", "キットのパイロンの軸データを読み込めませんでした", "키트의 파일런 축 데이터를 읽을 수 없습니다",
        "no se pudieron leer los pivotes de pilón del kit", "не удалось прочитать опорные точки пилонов из набора", "não foi possível ler os pivôs de pilone do kit", "δεν ήταν δυνατή η ανάγνωση των σημείων περιστροφής των πυλώνων του kit",
        "die Pylon-Drehpunkte des Kits konnten nicht gelesen werden", "impossible de lire les pivots de pylône du kit", "impossible de lire les pivots de pylône du kit", "nie udało się odczytać punktów obrotu pylonów z zestawu", "не вдалося прочитати опорні точки пілонів із набору";
    no_weapon_model: "No .glb to show. The mod may ship only Godot's imported model.", "没有可显示的 .glb。此模组可能只包含 Godot 导入后的模型。", "沒有可顯示的 .glb。此模組可能只包含 Godot 匯入後的模型。", "表示できる .glb がありません。このMODには Godot でインポート済みのモデルしかない可能性があります。", "표시할 .glb가 없습니다. 이 모드는 Godot로 가져온 모델만 포함할 수 있습니다.",
        "No hay ningún .glb que mostrar. Puede que el mod solo incluya el modelo importado de Godot.", "Нет .glb для показа. Возможно, в моде есть только модель, импортированная Godot.", "Não há .glb para exibir. O mod pode trazer apenas o modelo importado do Godot.", "Δεν υπάρχει .glb για εμφάνιση. Ίσως το mod περιέχει μόνο το εισαγμένο μοντέλο του Godot.",
        "Keine .glb zum Anzeigen. Der Mod enthält vielleicht nur das von Godot importierte Modell.", "Aucun .glb à afficher. Le mod ne contient peut-être que le modèle importé par Godot.", "Aucun .glb à afficher. Le mod ne contient peut-être que le modèle importé par Godot.", "Brak .glb do pokazania. Mod może zawierać tylko model zaimportowany przez Godota.", "Немає .glb для показу. Можливо, мод містить лише імпортовану Godot модель.";
    play: "Play", "播放", "播放", "再生", "재생",
        "Reproducir", "Играть", "Tocar", "Αναπαραγωγή",
        "Abspielen", "Lire", "Lire", "Odtwórz", "Грати";
    stop: "Stop", "停止", "停止", "停止", "정지",
        "Detener", "Стоп", "Parar", "Διακοπή",
        "Stopp", "Arrêter", "Arrêter", "Zatrzymaj", "Стоп";
    cant_play_games_own: "The game's sounds are packed inside the game, so only your own files can be played.", "游戏自带的声音封装在游戏内部，只能播放你自己的文件。", "遊戲自帶的聲音封裝在遊戲內部，只能播放你自己的檔案。", "ゲームの効果音はゲーム内にまとめられているため、自分で追加したファイルのみ再生できます。", "게임 자체의 소리는 게임 안에 묶여 있어 사용자 파일만 재생할 수 있습니다.",
        "Los sonidos del juego van empaquetados dentro del juego, así que solo se pueden reproducir tus propios archivos.", "Звуки игры упакованы внутри самой игры, поэтому прослушать можно только свои файлы.", "Os sons do jogo ficam empacotados dentro dele, então só é possível tocar os seus próprios arquivos.", "Οι ήχοι του παιχνιδιού είναι πακεταρισμένοι μέσα του, οπότε αναπαράγονται μόνο τα δικά σας αρχεία.",
        "Die Sounds des Spiels sind im Spiel verpackt, daher lassen sich nur eigene Dateien abspielen.", "Les sons du jeu sont empaquetés dans le jeu : seuls vos propres fichiers peuvent être lus.", "Les sons du jeu sont empaquetés dans le jeu : seuls vos propres fichiers peuvent être lus.", "Dźwięki gry są spakowane w grze, więc można odtwarzać tylko własne pliki.", "Звуки гри запаковані в саму гру, тому відтворити можна лише власні файли.";
    sound_missing: "That sound file isn't in the mod.", "模组中没有该声音文件。", "模組中沒有該聲音檔案。", "その音声ファイルはMODにありません。", "그 소리 파일이 모드에 없습니다.",
        "Ese archivo de sonido no está en el mod.", "Этого звукового файла нет в моде.", "Esse arquivo de som não está no mod.", "Αυτό το αρχείο ήχου δεν υπάρχει στο mod.",
        "Diese Sounddatei ist nicht im Mod.", "Ce fichier son n'est pas dans le mod.", "Ce fichier son n'est pas dans le mod.", "Tego pliku dźwiękowego nie ma w modzie.", "Цього звукового файлу немає в моді.";
    no_audio_output: "Can't open an audio output device.", "无法打开音频输出设备。", "無法開啟音訊輸出裝置。", "音声出力デバイスを開けません。", "오디오 출력 장치를 열 수 없습니다.",
        "No se puede abrir un dispositivo de salida de audio.", "Не удаётся открыть устройство вывода звука.", "Não foi possível abrir um dispositivo de saída de áudio.", "Δεν ανοίγει συσκευή εξόδου ήχου.",
        "Kein Audioausgabegerät verfügbar.", "Impossible d'ouvrir une sortie audio.", "Impossible d'ouvrir une sortie audio.", "Nie można otworzyć urządzenia wyjścia dźwięku.", "Не вдається відкрити пристрій виведення звуку.";
    editor_filter: "Filter by mod or item…", "按模组或项目筛选…", "依模組或項目篩選…", "MOD名や項目名で絞り込み…", "모드 또는 항목으로 필터…",
        "Filtrar por mod u objeto…", "Фильтр по моду или предмету…", "Filtrar por mod ou item…", "Φίλτρο κατά mod ή αντικείμενο…",
        "Nach Mod oder Gegenstand filtern…", "Filtrer par mod ou objet…", "Filtrer par mod ou objet…", "Filtruj po modzie lub przedmiocie…", "Фільтр за модом або предметом…";
    badge_gun: "GUN", "枪械", "槍械", "銃", "총기",
        "ARMA", "ОРУЖИЕ", "ARMA", "ΟΠΛΟ",
        "WAFFE", "ARME", "ARME", "BROŃ", "ЗБРОЯ";
    badge_shield: "SHIELD", "盾牌", "盾牌", "シールド", "방패",
        "ESCUDO", "ЩИТ", "ESCUDO", "ΑΣΠΙΔΑ",
        "SCHILD", "BOUCLIER", "BOUCLIER", "TARCZA", "ЩИТ";
    badge_rack: "RACK", "挂架", "掛架", "ラック", "랙",
        "CONTENEDOR", "ПУСКОВАЯ", "LANÇADOR", "ΒΑΣΗ",
        "GESTELL", "RACK", "RACK", "ZASOBNIK", "ПУСКОВА";
    badge_machine: "MACHINE", "机体", "機體", "機体", "기체",
        "MÁQUINA", "МАШИНА", "MÁQUINA", "ΜΗΧΑΝΗΜΑ",
        "MASCHINE", "MACHINE", "MACHINE", "MASZYNA", "МАШИНА";
    badge_beta: "BETA", "BETA", "BETA", "BETA", "BETA",
        "BETA", "БЕТА", "BETA", "BETA",
        "BETA", "BETA", "BETA", "BETA", "BETA";
    badge_pilots: "PILOTS", "驾驶员", "駕駛員", "パイロット", "파일럿",
        "PILOTOS", "ПИЛОТЫ", "PILOTOS", "ΠΙΛΟΤΟΙ",
        "PILOTEN", "PILOTES", "PILOTES", "PILOCI", "ПІЛОТИ";
    pilot_classes: "Pilot classes", "驾驶员职级", "駕駛員職級", "パイロットのクラス", "파일럿 등급",
        "Clases de piloto", "Классы пилотов", "Classes de piloto", "Κλάσεις πιλότων",
        "Pilotenklassen", "Classes de pilote", "Classes de pilote", "Klasy pilotów", "Класи пілотів";
    set_value: "Set", "设置", "設定", "設定", "설정",
        "Definir", "Задать", "Definir", "Ορισμός",
        "Setzen", "Définir", "Définir", "Ustaw", "Задати";
    ace_style_note: "An ACE's blade style (ace_styles) can override these sword values.", "ACE 的剑术风格（ace_styles）可能覆盖这些剑术数值。", "ACE 的劍術風格（ace_styles）可能覆蓋這些劍術數值。", "ACE の剣のスタイル（ace_styles）が、これらの剣の値を上書きすることがあります。", "ACE의 검술 스타일(ace_styles)이 이 검술 값을 덮어쓸 수 있습니다.",
        "El estilo de hoja de un ACE (ace_styles) puede sustituir estos valores de espada.", "Стиль клинка аса (ace_styles) может перекрывать эти значения меча.", "O estilo de lâmina de um ACE (ace_styles) pode substituir estes valores de espada.", "Το στιλ λεπίδας ενός ACE (ace_styles) μπορεί να υπερισχύσει αυτών των τιμών σπαθιού.",
        "Der Klingenstil eines ACE (ace_styles) kann diese Schwertwerte überschreiben.", "Le style de lame d'un ACE (ace_styles) peut remplacer ces valeurs d'épée.", "Le style de lame d'un ACE (ace_styles) peut remplacer ces valeurs d'épée.", "Styl ostrza asa (ace_styles) może nadpisać te wartości miecza.", "Стиль клинка аса (ace_styles) може перекривати ці значення меча.";
    badge_patch: "PATCH", "补丁", "修補檔", "パッチ", "패치",
        "PARCHE", "ПАТЧ", "PATCH", "ΔΙΟΡΘΩΣΗ",
        "PATCH", "PATCH", "PATCH", "ŁATKA", "ПАТЧ";
    beta_classes: "BETA classes", "BETA 种类", "BETA 種類", "BETA の種類", "BETA 종류",
        "Clases de BETA", "Классы БЕТА", "Classes de BETA", "Κλάσεις BETA",
        "BETA-Klassen", "Classes de BETA", "Classes de BETA", "Klasy BETA", "Класи BETA";
    beta_body_card: "Health and movement", "生命与机动", "生命與機動", "耐久力と機動", "체력과 기동",
        "Salud y movimiento", "Здоровье и движение", "Vida e movimento", "Ζωή και κίνηση",
        "Gesundheit und Bewegung", "Santé et déplacement", "Santé et déplacement", "Zdrowie i ruch", "Здоров'я та рух";
    beta_attack_card: "Attacks", "攻击", "攻擊", "攻撃", "공격",
        "Ataques", "Атаки", "Ataques", "Επιθέσεις",
        "Angriffe", "Attaques", "Attaques", "Ataki", "Атаки";
    beta_multiplayer: "The host runs the BETA. In multiplayer everyone needs the same files, so share your edited mod with the people you play with.", "BETA 由房主运行。多人游戏要求所有人的文件一致，请把修改后的模组分享给一起玩的人。", "BETA 由房主運行。多人遊戲要求所有人的檔案一致，請把修改後的模組分享給一起玩的人。", "BETA はホストが動かします。マルチプレイでは全員が同じファイルを必要とするため、編集したMODは一緒に遊ぶ人と共有してください。", "BETA는 호스트가 구동합니다. 멀티플레이에서는 모두 같은 파일이 필요하므로 편집한 모드를 함께 플레이하는 사람들과 공유하세요.",
        "El anfitrión controla a los BETA. En multijugador todos necesitan los mismos archivos, así que comparte tu mod editado con quienes juegas.", "БЕТА управляются хостом. В мультиплеере всем нужны одинаковые файлы, поэтому поделитесь изменённым модом с теми, с кем играете.", "O host controla os BETA. No multijogador todos precisam dos mesmos arquivos, então compartilhe o mod editado com quem joga com você.", "Ο host εκτελεί τους BETA. Στο παιχνίδι πολλών παικτών όλοι χρειάζονται τα ίδια αρχεία, οπότε μοιραστείτε το επεξεργασμένο mod με όσους παίζετε.",
        "Der Host steuert die BETA. Im Mehrspieler brauchen alle dieselben Dateien, teile also deinen bearbeiteten Mod mit deinen Mitspielern.", "L'hôte fait tourner les BETA. En multijoueur, tout le monde a besoin des mêmes fichiers : partagez votre mod modifié avec vos partenaires.", "L'hôte fait tourner les BETA. En multijoueur, tout le monde a besoin des mêmes fichiers : partagez votre mod modifié avec vos partenaires.", "BETA prowadzi host. W grze wieloosobowej wszyscy potrzebują tych samych plików, więc udostępnij zmieniony mod osobom, z którymi grasz.", "BETA керує хост. У мережевій грі всім потрібні однакові файли, тож поділіться зміненим модом з тими, з ким граєте.";
    beta_light_rounds: "Light rounds", "轻型弹药", "輕型彈藥", "軽い弾", "경량탄",
        "Munición ligera", "Лёгкие снаряды", "Munição leve", "Ελαφρά βλήματα",
        "Leichte Geschosse", "Munitions légères", "Munitions légères", "Lekkie pociski", "Легкі снаряди";
    beta_heavy_rounds: "Heavy rounds", "重型弹药", "重型彈藥", "重い弾", "중량탄",
        "Munición pesada", "Тяжёлые снаряды", "Munição pesada", "Βαριά βλήματα",
        "Schwere Geschosse", "Munitions lourdes", "Munitions lourdes", "Ciężkie pociski", "Важкі снаряди";
    beta_crest: "Crest", "甲壳冠", "甲殼冠", "外殻冠", "외각 볏",
        "Cresta", "Гребень", "Crista", "Λοφίο",
        "Kamm", "Crête", "Crête", "Grzebień", "Гребінь";
    beta_front: "Front", "正面", "正面", "正面", "정면",
        "Frente", "Перед", "Frente", "Μπροστά",
        "Front", "Avant", "Avant", "Przód", "Перед";
    beta_flank: "Flank", "侧面", "側面", "側面", "측면",
        "Flanco", "Бок", "Flanco", "Πλευρό",
        "Flanke", "Flanc", "Flanc", "Bok", "Бік";
    beta_back: "Back", "背面", "背面", "背面", "후면",
        "Atrás", "Назад", "Trás", "Πίσω",
        "Hinten", "Arrière", "Arrière", "Do tyłu", "Назад";
    beta_legs: "Legs", "腿部", "腿部", "脚部", "다리",
        "Patas", "Ноги", "Pernas", "Πόδια",
        "Beine", "Pattes", "Pattes", "Nogi", "Ноги";
    beta_belly: "Belly", "腹部", "腹部", "腹部", "배",
        "Vientre", "Брюхо", "Barriga", "Κοιλιά",
        "Bauch", "Ventre", "Ventre", "Brzuch", "Черево";
    beta_hp: "Health", "生命值", "生命值", "耐久力", "체력",
        "Salud", "Здоровье", "Vida", "Ζωή",
        "Gesundheit", "Santé", "Santé", "Zdrowie", "Здоров'я";
    beta_hp_help: "Hit points. Each one still varies a little around it.", "耐久值。每只个体仍会略有浮动。", "耐久值。每隻個體仍會略有浮動。", "耐久力。個体ごとに少し差があります。", "내구도. 개체마다 조금씩 차이가 납니다.",
        "Puntos de vida. Cada uno varía un poco alrededor de este valor.", "Очки здоровья. У каждой особи слегка различаются.", "Pontos de vida. Cada um ainda varia um pouco em torno disso.", "Πόντοι ζωής. Καθένας διαφέρει λίγο γύρω από αυτή την τιμή.",
        "Trefferpunkte. Jeder weicht noch etwas davon ab.", "Points de vie. Chacun varie encore un peu autour.", "Points de vie. Chacun varie encore un peu autour.", "Punkty życia. Każdy osobnik nieco odbiega od tej wartości.", "Очки здоров'я. У кожної особини трохи відрізняються.";
    beta_speed: "Speed", "移动速度", "移動速度", "移動速度", "이동 속도",
        "Velocidad", "Скорость", "Velocidade", "Ταχύτητα",
        "Tempo", "Vitesse", "Vitesse", "Prędkość", "Швидкість";
    beta_speed_help: "How fast it runs.", "奔跑的速度。", "奔跑的速度。", "走る速さです。", "달리는 속도입니다.",
        "Lo rápido que corre.", "Насколько быстро бегает.", "Quão rápido corre.", "Πόσο γρήγορα τρέχει.",
        "Wie schnell er läuft.", "Sa vitesse de course.", "Sa vitesse de course.", "Jak szybko biega.", "Як швидко бігає.";
    beta_size: "Size", "体型", "體型", "大きさ", "크기",
        "Tamaño", "Размер", "Tamanho", "Μέγεθος",
        "Größe", "Taille", "Taille", "Rozmiar", "Розмір";
    beta_size_help: "Times its model. Its hit volumes and reach follow.", "模型的倍数。受击范围和攻击距离随之改变。", "模型的倍數。受擊範圍和攻擊距離隨之改變。", "モデルの倍率です。当たり判定と攻撃の届く距離も変わります。", "모델의 배율입니다. 피격 범위와 공격 거리도 함께 바뀝니다.",
        "Multiplica su modelo. Sus volúmenes de impacto y alcance le siguen.", "Множитель модели. Зоны попадания и дальность удара меняются вместе с ней.", "Multiplica o modelo. Os volumes de acerto e o alcance acompanham.", "Πολλαπλασιάζει το μοντέλο του. Οι όγκοι πρόσκρουσης και η εμβέλεια ακολουθούν.",
        "Vielfaches des Modells. Trefferzonen und Reichweite folgen.", "Multiplie son modèle. Ses volumes d'impact et sa portée suivent.", "Multiplie son modèle. Ses volumes d'impact et sa portée suivent.", "Mnożnik modelu. Strefy trafień i zasięg zmieniają się razem z nim.", "Множник моделі. Зони влучання та досяжність змінюються разом з нею.";
    beta_turn: "Turn", "转向", "轉向", "旋回", "선회",
        "Giro", "Поворот", "Giro", "Στροφή",
        "Drehung", "Rotation", "Rotation", "Skręt", "Поворот";
    beta_turn_help: "Degrees a second it swings round.", "每秒转向的角度。", "每秒轉向的角度。", "1秒間に向きを変える角度（度）です。", "초당 방향을 바꾸는 각도(도)입니다.",
        "Grados por segundo que gira.", "Градусы в секунду при развороте.", "Graus por segundo que ele vira.", "Μοίρες το δευτερόλεπτο που στρίβει.",
        "Grad pro Sekunde beim Wenden.", "Degrés par seconde de rotation.", "Degrés par seconde de rotation.", "Stopnie na sekundę przy obrocie.", "Градуси за секунду під час розвороту.";
    beta_turn_slow: "Turn when slow", "低速转向", "低速轉向", "低速時の旋回", "저속 선회",
        "Giro a baja velocidad", "Поворот на малой скорости", "Giro em baixa velocidade", "Στροφή σε χαμηλή ταχύτητα",
        "Drehung bei langsamer Fahrt", "Rotation à faible allure", "Rotation à faible allure", "Skręt przy małej prędkości", "Поворот на малій швидкості";
    beta_turn_slow_help: "Degrees a second its charge turns at a crawl.", "冲锋低速时每秒转向的角度。", "衝鋒低速時每秒轉向的角度。", "突撃が低速のときの1秒あたりの旋回角度です。", "돌격이 느릴 때 초당 선회 각도입니다.",
        "Grados por segundo que gira su carga a paso lento.", "Градусы в секунду при развороте тарана на малом ходу.", "Graus por segundo que a investida vira quando lenta.", "Μοίρες το δευτερόλεπτο που στρίβει η έφοδός του όταν πάει αργά.",
        "Grad pro Sekunde, die sein Ansturm im Schritttempo dreht.", "Degrés par seconde de sa charge au ralenti.", "Degrés par seconde de sa charge au ralenti.", "Stopnie na sekundę, o jakie skręca szarża przy małej prędkości.", "Градуси за секунду, на які повертає таран на малому ході.";
    beta_accel: "Acceleration", "加速度", "加速度", "加速度", "가속도",
        "Aceleración", "Ускорение", "Aceleração", "Επιτάχυνση",
        "Beschleunigung", "Accélération", "Accélération", "Przyspieszenie", "Прискорення";
    beta_accel_help: "Speed gained off the mark, in m/s².", "起步时的加速度（m/s²）。", "起步時的加速度（m/s²）。", "走り出しの加速度（m/s²）です。", "출발할 때의 가속도(m/s²)입니다.",
        "Velocidad ganada al arrancar, en m/s².", "Прирост скорости со старта, в м/с².", "Velocidade ganha na arrancada, em m/s².", "Ταχύτητα που κερδίζει στην εκκίνηση, σε m/s².",
        "Tempogewinn beim Anlaufen, in m/s².", "Vitesse gagnée au démarrage, en m/s².", "Vitesse gagnée au démarrage, en m/s².", "Przyrost prędkości przy starcie, w m/s².", "Приріст швидкості зі старту, у м/с².";
    beta_accel_top: "Acceleration near top speed", "接近极速时的加速度", "接近極速時的加速度", "最高速付近の加速度", "최고 속도 부근 가속도",
        "Aceleración cerca del máximo", "Ускорение у предела скорости", "Aceleração perto do máximo", "Επιτάχυνση κοντά στο μέγιστο",
        "Beschleunigung nahe Höchsttempo", "Accélération près du maximum", "Accélération près du maximum", "Przyspieszenie blisko maksimum", "Прискорення біля максимуму";
    beta_accel_top_help: "What its acceleration eases to, in m/s².", "加速度最终降到的数值（m/s²）。", "加速度最終降到的數值（m/s²）。", "加速度が落ち着く値（m/s²）です。", "가속도가 줄어 도달하는 값(m/s²)입니다.",
        "A lo que baja su aceleración, en m/s².", "До чего спадает ускорение, в м/с².", "Para quanto a aceleração cai, em m/s².", "Η τιμή στην οποία πέφτει η επιτάχυνση, σε m/s².",
        "Worauf die Beschleunigung abfällt, in m/s².", "Valeur vers laquelle l'accélération retombe, en m/s².", "Valeur vers laquelle l'accélération retombe, en m/s².", "Do tylu spada przyspieszenie, w m/s².", "До чого спадає прискорення, у м/с².";
    beta_brake: "Braking", "减速度", "減速度", "減速度", "감속도",
        "Frenado", "Торможение", "Frenagem", "Πέδηση",
        "Bremsen", "Freinage", "Freinage", "Hamowanie", "Гальмування";
    beta_brake_help: "Speed lost after it overshoots, in m/s².", "冲过目标后的减速度（m/s²）。", "衝過目標後的減速度（m/s²）。", "通り過ぎた後の減速度（m/s²）です。", "지나친 뒤의 감속도(m/s²)입니다.",
        "Velocidad perdida tras pasarse de largo, en m/s².", "Потеря скорости после проскока, в м/с².", "Velocidade perdida depois de passar do alvo, em m/s².", "Ταχύτητα που χάνει αφού προσπεράσει, σε m/s².",
        "Tempoverlust nach dem Vorbeischießen, in m/s².", "Vitesse perdue après avoir dépassé, en m/s².", "Vitesse perdue après avoir dépassé, en m/s².", "Utrata prędkości po przestrzeleniu celu, w m/s².", "Втрата швидкості після проскакування, у м/с².";
    beta_wind_min: "Wind-up, shortest", "蓄力时间（最短）", "蓄力時間（最短）", "予備動作（最短）", "준비 동작(최단)",
        "Preparación mínima", "Замах, минимум", "Preparação mínima", "Ελάχιστη προετοιμασία",
        "Kürzestes Ausholen", "Armement minimal", "Armement minimal", "Najkrótsze przygotowanie", "Підготовка, мінімум";
    beta_wind_max: "Wind-up, longest", "蓄力时间（最长）", "蓄力時間（最長）", "予備動作（最長）", "준비 동작(최장)",
        "Preparación máxima", "Замах, максимум", "Preparação máxima", "Μέγιστη προετοιμασία",
        "Längstes Ausholen", "Armement maximal", "Armement maximal", "Najdłuższe przygotowanie", "Підготовка, максимум";
    beta_wind_help: "Seconds it crouches before a leap, which warns of it.", "扑击前下蹲的秒数，是扑击的预兆。", "撲擊前下蹲的秒數，是撲擊的預兆。", "跳びかかる前にかがむ秒数で、予兆になります。", "도약 전에 웅크리는 시간(초)이며 예고가 됩니다.",
        "Segundos que se agacha antes de saltar, lo que lo avisa.", "Сколько секунд приседает перед прыжком, предупреждая о нём.", "Segundos agachado antes de saltar, o que avisa o salto.", "Δευτερόλεπτα που μαζεύεται πριν πηδήξει, προειδοποιώντας.",
        "Sekunden, die er sich vor dem Sprung duckt und ihn so ankündigt.", "Secondes accroupi avant un bond, qui l'annoncent.", "Secondes accroupi avant un bond, qui l'annoncent.", "Ile sekund przysiada przed skokiem, co go zapowiada.", "Скільки секунд присідає перед стрибком, попереджаючи про нього.";
    beta_leap_cd_min: "Leap wait, shortest", "扑击间隔（最短）", "撲擊間隔（最短）", "跳躍の待ち（最短）", "도약 대기(최단)",
        "Espera entre saltos, mínima", "Пауза после прыжка, минимум", "Espera do salto, mínima", "Αναμονή άλματος, ελάχιστη",
        "Sprungpause, kürzeste", "Attente de bond, minimale", "Attente de bond, minimale", "Przerwa między skokami, najkrótsza", "Пауза між стрибками, мінімум";
    beta_leap_cd_max: "Leap wait, longest", "扑击间隔（最长）", "撲擊間隔（最長）", "跳躍の待ち（最長）", "도약 대기(최장)",
        "Espera entre saltos, máxima", "Пауза после прыжка, максимум", "Espera do salto, máxima", "Αναμονή άλματος, μέγιστη",
        "Sprungpause, längste", "Attente de bond, maximale", "Attente de bond, maximale", "Przerwa między skokami, najdłuższa", "Пауза між стрибками, максимум";
    beta_leap_cd_help: "Seconds it waits after a leap that missed.", "扑击落空后的等待秒数。", "撲擊落空後的等待秒數。", "跳びかかりを外した後の待ち時間（秒）です。", "도약이 빗나간 뒤 기다리는 시간(초)입니다.",
        "Segundos que espera tras un salto fallido.", "Секунды ожидания после промахнувшегося прыжка.", "Segundos de espera após um salto que errou.", "Δευτερόλεπτα αναμονής μετά από άστοχο άλμα.",
        "Sekunden Wartezeit nach einem verfehlten Sprung.", "Secondes d'attente après un bond manqué.", "Secondes d'attente après un bond manqué.", "Sekundy czekania po nieudanym skoku.", "Секунди очікування після невдалого стрибка.";
    beta_ram_dmg: "Ram damage", "冲撞伤害", "衝撞傷害", "体当たりダメージ", "충돌 피해",
        "Daño de embestida", "Урон от тарана", "Dano de investida", "Ζημιά εμβολισμού",
        "Rammschaden", "Dégâts de percussion", "Dégâts de percussion", "Obrażenia od taranowania", "Шкода від тарану";
    beta_ram_dmg_help: "What a TSF's legs take ramming through one.", "战术机撞开它时腿部受到的伤害。", "戰術機撞開它時腿部受到的傷害。", "戦術機が突き抜けるときに脚が受けるダメージです。", "전술기가 들이받고 지나갈 때 다리가 받는 피해입니다.",
        "Lo que reciben las patas de un TSF al embestir a uno.", "Сколько получают ноги TSF, таранящего такую особь.", "O que as pernas de um TSF sofrem ao atropelar um.", "Όση ζημιά δέχονται τα πόδια ενός TSF που τον εμβολίζει.",
        "Was die Beine eines TSF beim Durchrammen abbekommen.", "Ce que prennent les jambes d'un TSF qui en percute un.", "Ce que prennent les jambes d'un TSF qui en percute un.", "Ile dostają nogi TSF taranującego takiego przeciwnika.", "Скільки отримують ноги TSF, що таранить таку особину.";
    beta_ram_dmg_v: "Ram damage by speed", "随速度增加的冲撞伤害", "隨速度增加的衝撞傷害", "速度による体当たりダメージ", "속도 비례 충돌 피해",
        "Daño de embestida por velocidad", "Урон тарана от скорости", "Dano de investida por velocidade", "Ζημιά εμβολισμού ανά ταχύτητα",
        "Rammschaden je Tempo", "Dégâts de percussion selon la vitesse", "Dégâts de percussion selon la vitesse", "Obrażenia taranowania od prędkości", "Шкода тарану від швидкості";
    beta_ram_dmg_v_help: "Added to the ram damage, times the speed.", "乘以速度后加到冲撞伤害上。", "乘以速度後加到衝撞傷害上。", "速度を掛けて体当たりダメージに加えます。", "속도를 곱해 충돌 피해에 더합니다.",
        "Se suma al daño de embestida, multiplicado por la velocidad.", "Прибавляется к урону тарана, умноженное на скорость.", "Somado ao dano de investida, vezes a velocidade.", "Προστίθεται στη ζημιά εμβολισμού, πολλαπλασιασμένο με την ταχύτητα.",
        "Wird mal Geschwindigkeit zum Rammschaden addiert.", "Ajouté aux dégâts de percussion, multiplié par la vitesse.", "Ajouté aux dégâts de percussion, multiplié par la vitesse.", "Dodawane do obrażeń taranowania, pomnożone przez prędkość.", "Додається до шкоди тарану, помножене на швидкість.";
    beta_bite: "Bite", "啃咬", "啃咬", "噛みつき", "물기",
        "Mordisco", "Укус", "Mordida", "Δάγκωμα",
        "Biss", "Morsure", "Morsure", "Ugryzienie", "Укус";
    beta_bite_help: "Damage to a pilot on foot or an allied unit.", "对徒步驾驶员或友军单位的伤害。", "對徒步駕駛員或友軍單位的傷害。", "徒歩の衛士や味方ユニットへのダメージです。", "도보 중인 위사나 아군 유닛에게 주는 피해입니다.",
        "Daño a un piloto a pie o a una unidad aliada.", "Урон пешему пилоту или союзному юниту.", "Dano a um piloto a pé ou a uma unidade aliada.", "Ζημιά σε πεζό πιλότο ή συμμαχική μονάδα.",
        "Schaden an einem Piloten zu Fuß oder einer verbündeten Einheit.", "Dégâts à un pilote à pied ou à une unité alliée.", "Dégâts à un pilote à pied ou à une unité alliée.", "Obrażenia zadawane pieszemu pilotowi lub sojuszniczej jednostce.", "Шкода пішому пілоту чи союзному підрозділу.";
    beta_slam_torso: "Slam, torso", "重击（躯干）", "重擊（軀幹）", "叩きつけ（胴体）", "내려치기(동체)",
        "Embestida, torso", "Удар, торс", "Pancada, torso", "Χτύπημα, κορμός",
        "Schmetterschlag, Torso", "Coup, torse", "Coup, torse", "Uderzenie, tułów", "Удар, торс";
    beta_slam_down_torso: "Slam on a downed machine", "对倒地机体的重击", "對倒地機體的重擊", "倒れた機体への叩きつけ", "쓰러진 기체 내려치기",
        "Embestida a una máquina derribada", "Удар по упавшей машине", "Pancada em máquina caída", "Χτύπημα σε πεσμένο μηχάνημα",
        "Schmetterschlag auf liegende Maschine", "Coup sur une machine à terre", "Coup sur une machine à terre", "Uderzenie w powaloną maszynę", "Удар по поваленій машині";
    beta_slam_leg: "Slam, each leg", "重击（每条腿）", "重擊（每條腿）", "叩きつけ（脚ごと）", "내려치기(다리마다)",
        "Embestida, cada pierna", "Удар, каждая нога", "Pancada, cada perna", "Χτύπημα, κάθε πόδι",
        "Schmetterschlag, je Bein", "Coup, chaque jambe", "Coup, chaque jambe", "Uderzenie, każda noga", "Удар, кожна нога";
    beta_slam_pintle: "Slam, each pylon mount", "重击（每个挂架基座）", "重擊（每個掛架基座）", "叩きつけ（パイロン基部ごと）", "내려치기(파일런 마운트마다)",
        "Embestida, cada montura de pilón", "Удар, каждое крепление пилона", "Pancada, cada suporte de pilone", "Χτύπημα, κάθε βάση πυλώνα",
        "Schmetterschlag, je Pylonhalterung", "Coup, chaque attache de pylône", "Coup, chaque attache de pylône", "Uderzenie, każde mocowanie pylonu", "Удар, кожне кріплення пілона";
    beta_swipe_arm: "Swipe, arm", "横扫（手臂）", "橫掃（手臂）", "薙ぎ払い（腕）", "후려치기(팔)",
        "Zarpazo, brazo", "Взмах, рука", "Golpe, braço", "Σάρωση, βραχίονας",
        "Hieb, Arm", "Balayage, bras", "Balayage, bras", "Zamach, ramię", "Змах, рука";
    beta_swipe_torso: "Swipe, torso", "横扫（躯干）", "橫掃（軀幹）", "薙ぎ払い（胴体）", "후려치기(동체)",
        "Zarpazo, torso", "Взмах, торс", "Golpe, torso", "Σάρωση, κορμός",
        "Hieb, Torso", "Balayage, torse", "Balayage, torse", "Zamach, tułów", "Змах, торс";
    beta_swipe_head: "Swipe, head", "横扫（头部）", "橫掃（頭部）", "薙ぎ払い（頭部）", "후려치기(머리)",
        "Zarpazo, cabeza", "Взмах, голова", "Golpe, cabeça", "Σάρωση, κεφάλι",
        "Hieb, Kopf", "Balayage, tête", "Balayage, tête", "Zamach, głowa", "Змах, голова";
    beta_swipe_pintle: "Swipe, pylon mount", "横扫（挂架基座）", "橫掃（掛架基座）", "薙ぎ払い（パイロン基部）", "후려치기(파일런 마운트)",
        "Zarpazo, montura de pilón", "Взмах, крепление пилона", "Golpe, suporte de pilone", "Σάρωση, βάση πυλώνα",
        "Hieb, Pylonhalterung", "Balayage, attache de pylône", "Balayage, attache de pylône", "Zamach, mocowanie pylonu", "Змах, кріплення пілона";
    beta_damage_help: "Damage to a TSF's part: the torso has 150, the head, arms and legs 100, a pylon mount 60.", "对战术机部位的伤害：躯干 150，头、臂、腿各 100，挂架基座 60。", "對戰術機部位的傷害：軀幹 150，頭、臂、腿各 100，掛架基座 60。", "戦術機の部位へのダメージです。胴体は150、頭・腕・脚は100、パイロン基部は60です。", "전술기 부위에 주는 피해입니다. 동체 150, 머리·팔·다리 100, 파일런 마운트 60입니다.",
        "Daño a una parte de un TSF: el torso tiene 150; cabeza, brazos y piernas 100; una montura de pilón 60.", "Урон части TSF: у торса 150, у головы, рук и ног по 100, у крепления пилона 60.", "Dano a uma parte do TSF: o torso tem 150; cabeça, braços e pernas 100; um suporte de pilone 60.", "Ζημιά σε μέρος ενός TSF: ο κορμός έχει 150, το κεφάλι, τα χέρια και τα πόδια 100, μια βάση πυλώνα 60.",
        "Schaden an einem TSF-Teil: Torso 150, Kopf, Arme und Beine 100, eine Pylonhalterung 60.", "Dégâts à une partie de TSF : le torse a 150, la tête, les bras et les jambes 100, une attache de pylône 60.", "Dégâts à une partie de TSF : le torse a 150, la tête, les bras et les jambes 100, une attache de pylône 60.", "Obrażenia części TSF: tułów ma 150, głowa, ręce i nogi po 100, mocowanie pylonu 60.", "Шкода частині TSF: торс має 150, голова, руки й ноги по 100, кріплення пілона 60.";
    beta_pounce_pin: "Pounce pin, torso", "扑倒压制（躯干）", "撲倒壓制（軀幹）", "飛びつき拘束（胴体）", "덮치기 제압(동체)",
        "Placaje, torso", "Прижатие прыжком, торс", "Bote, torso", "Καθήλωση, κορμός",
        "Sprunggriff, Torso", "Plaquage, torse", "Plaquage, torse", "Przygniecenie, tułów", "Притискання, торс";
    beta_pounce_pin_help: "Damage to the torso when a pounce drags a machine down.", "扑击把机体拖倒时对躯干的伤害。", "撲擊把機體拖倒時對軀幹的傷害。", "飛びついて機体を引き倒すときの胴体へのダメージです。", "덮쳐 기체를 쓰러뜨릴 때 동체에 주는 피해입니다.",
        "Daño al torso cuando un salto derriba a una máquina.", "Урон торсу, когда прыжок валит машину.", "Dano ao torso quando um bote derruba a máquina.", "Ζημιά στον κορμό όταν ένα άλμα ρίχνει κάτω το μηχάνημα.",
        "Torsoschaden, wenn ein Sprung eine Maschine zu Boden reißt.", "Dégâts au torse quand un bond plaque une machine au sol.", "Dégâts au torse quand un bond plaque une machine au sol.", "Obrażenia tułowia, gdy skok powala maszynę.", "Шкода торсу, коли стрибок валить машину.";
    beta_ally_slam: "Slam on an ally", "对友军的重击", "對友軍的重擊", "味方への叩きつけ", "아군 내려치기",
        "Embestida a un aliado", "Удар по союзнику", "Pancada em aliado", "Χτύπημα σε σύμμαχο",
        "Schmetterschlag auf Verbündete", "Coup sur un allié", "Coup sur un allié", "Uderzenie w sojusznika", "Удар по союзнику";
    beta_ally_swipe: "Swipe on an ally", "对友军的横扫", "對友軍的橫掃", "味方への薙ぎ払い", "아군 후려치기",
        "Zarpazo a un aliado", "Взмах по союзнику", "Golpe em aliado", "Σάρωση σε σύμμαχο",
        "Hieb auf Verbündete", "Balayage sur un allié", "Balayage sur un allié", "Zamach na sojusznika", "Змах по союзнику";
    beta_ally_help: "One blow on an allied vehicle or a defence.", "对友军载具或防御设施的单次伤害。", "對友軍載具或防禦設施的單次傷害。", "味方車両や防衛設備への一撃のダメージです。", "아군 차량이나 방어 시설에 가하는 한 번의 피해입니다.",
        "Un golpe a un vehículo aliado o una defensa.", "Один удар по союзной технике или укреплению.", "Um golpe num veículo aliado ou numa defesa.", "Ένα χτύπημα σε συμμαχικό όχημα ή άμυνα.",
        "Ein Schlag auf ein verbündetes Fahrzeug oder eine Verteidigung.", "Un coup sur un véhicule allié ou une défense.", "Un coup sur un véhicule allié ou une défense.", "Jeden cios w sojuszniczy pojazd lub umocnienie.", "Один удар по союзній техніці чи укріпленню.";
    beta_trample_v: "Trample speed", "践踏速度", "踐踏速度", "踏みつぶし速度", "짓밟기 속도",
        "Velocidad de pisoteo", "Скорость растаптывания", "Velocidade de atropelamento", "Ταχύτητα ποδοπατήματος",
        "Niedertrampeltempo", "Vitesse de piétinement", "Vitesse de piétinement", "Prędkość tratowania", "Швидкість розтоптування";
    beta_trample_v_help: "Above this speed it tramples a machine in its path instead of shoving it.", "超过此速度时，它会践踏挡路的机体而不是推开。", "超過此速度時，它會踐踏擋路的機體而不是推開。", "この速度を超えると、進路上の機体を押しのけず踏みつぶします。", "이 속도를 넘으면 앞을 막는 기체를 밀치지 않고 짓밟습니다.",
        "Por encima de esta velocidad pisotea una máquina en su camino en vez de apartarla.", "Быстрее этой скорости растаптывает машину на пути, а не отталкивает.", "Acima desta velocidade atropela a máquina no caminho em vez de empurrá-la.", "Πάνω από αυτή την ταχύτητα ποδοπατά ένα μηχάνημα στον δρόμο του αντί να το σπρώξει.",
        "Über diesem Tempo trampelt er eine Maschine im Weg nieder, statt sie wegzuschieben.", "Au-delà de cette vitesse, il piétine une machine sur sa route au lieu de la pousser.", "Au-delà de cette vitesse, il piétine une machine sur sa route au lieu de la pousser.", "Powyżej tej prędkości tratuje maszynę na drodze, zamiast ją spychać.", "Швидше за цю швидкість розтоптує машину на шляху, а не відштовхує.";
    beta_cord_slam: "Cord slam", "触手重击", "觸手重擊", "触手の叩きつけ", "촉수 내려치기",
        "Golpe de tentáculo", "Удар щупальцем", "Pancada de cordão", "Χτύπημα πλοκαμιού",
        "Tentakelschlag", "Coup de tentacule", "Coup de tentacule", "Uderzenie wicią", "Удар джгутом";
    beta_cord_slam_help: "Damage of the cord's slam on the torso.", "触手重击对躯干的伤害。", "觸手重擊對軀幹的傷害。", "触手の叩きつけが胴体に与えるダメージです。", "촉수 내려치기가 동체에 주는 피해입니다.",
        "Daño al torso del golpe de tentáculo.", "Урон торсу от удара щупальцем.", "Dano da pancada do cordão no torso.", "Ζημιά του χτυπήματος πλοκαμιού στον κορμό.",
        "Torsoschaden des Tentakelschlags.", "Dégâts du coup de tentacule sur le torse.", "Dégâts du coup de tentacule sur le torse.", "Obrażenia tułowia od uderzenia wicią.", "Шкода торсу від удару джгутом.";
    beta_soak: "Taken off each hit", "每次命中减伤", "每次命中減傷", "命中ごとの軽減", "명중당 감쇄",
        "Restado a cada impacto", "Вычитается из попадания", "Descontado de cada acerto", "Αφαιρείται από κάθε χτύπημα",
        "Abzug je Treffer", "Retiré à chaque impact", "Retiré à chaque impact", "Odejmowane od trafienia", "Віднімається від влучання";
    beta_soak_help: "A flat amount off each hit on its health. A 36 mm round does 1.5.", "每次命中生命值时固定减少的伤害。36 mm 弹造成 1.5。", "每次命中生命值時固定減少的傷害。36 mm 彈造成 1.5。", "耐久力への命中ごとに一定量を差し引きます。36 mm弾は1.5です。", "체력에 명중할 때마다 일정량을 뺍니다. 36 mm 탄은 1.5입니다.",
        "Una cantidad fija que se resta a cada impacto en su salud. Un proyectil de 36 mm hace 1,5.", "Постоянная величина, вычитаемая из урона по здоровью. Снаряд 36 мм наносит 1,5.", "Um valor fixo descontado de cada acerto na vida. Um projétil de 36 mm causa 1,5.", "Σταθερό ποσό που αφαιρείται από κάθε χτύπημα στη ζωή του. Ένα βλήμα 36 mm κάνει 1,5.",
        "Fester Abzug je Treffer auf die Gesundheit. Ein 36-mm-Geschoss macht 1,5.", "Une valeur fixe retirée à chaque impact sur sa santé. Un obus de 36 mm fait 1,5.", "Une valeur fixe retirée à chaque impact sur sa santé. Un obus de 36 mm fait 1,5.", "Stała wartość odejmowana od każdego trafienia w zdrowie. Pocisk 36 mm zadaje 1,5.", "Стала величина, що віднімається від шкоди здоров'ю. Снаряд 36 мм завдає 1,5.";
    beta_soak_floor: "Always gets through", "保底穿透比例", "保底穿透比例", "必ず通る割合", "최소 관통 비율",
        "Siempre atraviesa", "Всегда проходит", "Sempre passa", "Περνά πάντα",
        "Kommt immer durch", "Passe toujours", "Passe toujours", "Zawsze przechodzi", "Завжди проходить";
    beta_soak_floor_help: "The share of a hit that gets through however big the soak.", "无论减伤多大都会生效的伤害比例。", "無論減傷多大都會生效的傷害比例。", "軽減がいくら大きくても通るダメージの割合です。", "감쇄가 아무리 커도 들어가는 피해 비율입니다.",
        "La parte de un impacto que atraviesa por grande que sea la absorción.", "Доля попадания, проходящая при любом поглощении.", "A parte de um acerto que passa, por maior que seja a absorção.", "Το μερίδιο ενός χτυπήματος που περνά όσο μεγάλη κι αν είναι η απορρόφηση.",
        "Anteil eines Treffers, der trotz beliebig hoher Absorption durchkommt.", "La part d'un impact qui passe quelle que soit l'absorption.", "La part d'un impact qui passe quelle que soit l'absorption.", "Część trafienia przechodząca niezależnie od pochłaniania.", "Частка влучання, що проходить за будь-якого поглинання.";
    beta_slug_cost: "Slug pierce cost", "独头弹穿透损耗", "獨頭彈穿透損耗", "スラグ弾の貫通消費", "슬러그탄 관통 소모",
        "Coste de perforación del slug", "Расход пули на пробитие", "Custo de perfuração do slug", "Κόστος διάτρησης slug",
        "Durchschlagsverlust Slug", "Coût de perforation du slug", "Coût de perforation du slug", "Koszt przebicia breneką", "Витрата кулі на пробиття";
    beta_slug_cost_help: "The share of the hand gun's 120 mm slug spent going through one.", "手持枪械的 120 mm 独头弹穿过一只时消耗的能量比例。", "手持槍械的 120 mm 獨頭彈穿過一隻時消耗的能量比例。", "手持ち火器の120 mmスラグ弾が1体を貫くときに失う割合です。", "휴대 화기의 120 mm 슬러그탄이 한 개체를 관통할 때 소모하는 비율입니다.",
        "La parte del slug de 120 mm del arma de mano gastada al atravesar uno.", "Доля 120-мм пули ручного оружия, расходуемая на пробитие одной особи.", "A parte do slug de 120 mm da arma de mão gasta ao atravessar um.", "Το μερίδιο του slug 120 mm του όπλου χειρός που ξοδεύεται για να διαπεράσει έναν.",
        "Anteil des 120-mm-Slugs der Handwaffe, der beim Durchschlagen verbraucht wird.", "La part du slug de 120 mm de l'arme de main dépensée pour en traverser un.", "La part du slug de 120 mm de l'arme de main dépensée pour en traverser un.", "Część breneki 120 mm z broni ręcznej zużywana na przebicie jednego.", "Частка 120-мм кулі ручної зброї, що витрачається на пробиття однієї особини.";
    beta_ap_cost: "AP pierce cost", "穿甲弹穿透损耗", "穿甲彈穿透損耗", "徹甲弾の貫通消費", "철갑탄 관통 소모",
        "Coste de perforación AP", "Расход бронебойного на пробитие", "Custo de perfuração AP", "Κόστος διάτρησης AP",
        "Durchschlagsverlust AP", "Coût de perforation AP", "Coût de perforation AP", "Koszt przebicia AP", "Витрата бронебійного на пробиття";
    beta_ap_cost_help: "The same for the 120 mm and 57 mm AP rounds of the pylon cannons.", "挂架机炮的 120 mm 和 57 mm 穿甲弹的同类数值。", "掛架機砲的 120 mm 和 57 mm 穿甲彈的同類數值。", "パイロン砲の120 mmと57 mm徹甲弾についての同じ値です。", "파일런 기관포의 120 mm 및 57 mm 철갑탄에 대한 같은 값입니다.",
        "Lo mismo para los proyectiles AP de 120 y 57 mm de los cañones de pilón.", "То же для 120- и 57-мм бронебойных снарядов пилонных пушек.", "O mesmo para os projéteis AP de 120 mm e 57 mm dos canhões de pilone.", "Το ίδιο για τα βλήματα AP 120 mm και 57 mm των κανονιών πυλώνα.",
        "Dasselbe für die 120-mm- und 57-mm-AP-Geschosse der Pylonkanonen.", "De même pour les obus AP de 120 et 57 mm des canons de pylône.", "De même pour les obus AP de 120 et 57 mm des canons de pylône.", "To samo dla pocisków AP 120 mm i 57 mm z dział na pylonach.", "Те саме для 120- і 57-мм бронебійних снарядів пілонних гармат.";
    beta_claw_hp: "Claw health", "钳爪生命值", "鉗爪生命值", "爪の耐久力", "집게 체력",
        "Salud de las garras", "Здоровье клешней", "Vida das garras", "Ζωή δαγκάνας",
        "Klauengesundheit", "Santé des pinces", "Santé des pinces", "Zdrowie szczypiec", "Здоров'я клешень";
    beta_claw_hp_help: "Hit points of each claw.", "每只钳爪的耐久值。", "每隻鉗爪的耐久值。", "爪1本ごとの耐久力です。", "집게 하나의 내구도입니다.",
        "Puntos de vida de cada garra.", "Очки здоровья каждой клешни.", "Pontos de vida de cada garra.", "Πόντοι ζωής κάθε δαγκάνας.",
        "Trefferpunkte jeder Klaue.", "Points de vie de chaque pince.", "Points de vie de chaque pince.", "Punkty życia każdych szczypiec.", "Очки здоров'я кожної клешні.";
    beta_crest_square: "Square slug on the crest", "正中甲壳冠的独头弹", "正中甲殼冠的獨頭彈", "外殻冠に直角のスラグ弾", "볏에 직각으로 맞은 슬러그탄",
        "Slug de lleno en la cresta", "Прямое попадание пули в гребень", "Slug em cheio na crista", "Ευθεία βολή slug στο λοφίο",
        "Slug-Volltreffer auf den Kamm", "Slug en plein sur la crête", "Slug en plein sur la crête", "Breneka prosto w grzebień", "Пряме влучання кулі в гребінь";
    beta_crest_square_help: "The share of a 120 mm round that strikes the crest square.", "垂直命中甲壳冠的 120 mm 弹的伤害比例。", "垂直命中甲殼冠的 120 mm 彈的傷害比例。", "外殻冠に直角に当たった120 mm弾が通る割合です。", "볏에 직각으로 맞은 120 mm 탄이 통하는 비율입니다.",
        "La parte de un proyectil de 120 mm que golpea de lleno la cresta.", "Доля 120-мм снаряда, бьющего в гребень прямо.", "A parte de um projétil de 120 mm que atinge a crista em cheio.", "Το μερίδιο ενός βλήματος 120 mm που χτυπά το λοφίο κατευθείαν.",
        "Anteil eines 120-mm-Geschosses, das den Kamm frontal trifft.", "La part d'un obus de 120 mm qui frappe la crête de plein fouet.", "La part d'un obus de 120 mm qui frappe la crête de plein fouet.", "Część pocisku 120 mm uderzającego prostopadle w grzebień.", "Частка 120-мм снаряда, що б'є в гребінь прямо.";
    beta_side_back: "Flank and back kill time", "侧背击杀时间", "側背擊殺時間", "側背面の撃破時間", "측후면 처치 시간",
        "Tiempo de abatir por flanco y espalda", "Время убийства с боков и сзади", "Tempo de abate por flanco e costas", "Χρόνος εξόντωσης από πλάγια και πίσω",
        "Tötungszeit von Flanke und Rücken", "Temps d'élimination par le flanc et l'arrière", "Temps d'élimination par le flanc et l'arrière", "Czas zabicia od boku i tyłu", "Час убивства з боків і ззаду";
    beta_side_back_help: "The time to kill from the flank and back, against what the zones alone would give.", "从侧面和背面击杀所需时间，相对于仅按部位计算的倍数。", "從側面和背面擊殺所需時間，相對於僅按部位計算的倍數。", "側面や背面から倒すのにかかる時間の、部位の値だけの場合に対する倍率です。", "측면과 후면에서 처치하는 시간이 부위 값만 적용할 때의 몇 배인지입니다.",
        "El tiempo en abatirlo por el flanco y la espalda, frente a lo que darían las zonas solas.", "Время убийства с боков и сзади по сравнению с тем, что дали бы одни зоны.", "O tempo para abater pelo flanco e pelas costas, comparado ao que só as zonas dariam.", "Ο χρόνος εξόντωσης από τα πλάγια και πίσω, σε σχέση με όσο θα έδιναν οι ζώνες μόνες τους.",
        "Zeit zum Töten von Flanke und Rücken, verglichen mit dem, was die Zonen allein ergäben.", "Le temps d'élimination par le flanc et l'arrière, par rapport à ce que donneraient les zones seules.", "Le temps d'élimination par le flanc et l'arrière, par rapport à ce que donneraient les zones seules.", "Czas zabicia od boku i tyłu względem tego, co dałyby same strefy.", "Час убивства з боків і ззаду порівняно з тим, що дали б самі зони.";
    beta_knee_hp: "Knee health", "膝部生命值", "膝部生命值", "膝の耐久力", "무릎 체력",
        "Salud de las rodillas", "Здоровье коленей", "Vida dos joelhos", "Ζωή γονάτων",
        "Kniegesundheit", "Santé des genoux", "Santé des genoux", "Zdrowie kolan", "Здоров'я колін";
    beta_knee_hp_help: "Hit points of each knee.", "每个膝部的耐久值。", "每個膝部的耐久值。", "膝1つごとの耐久力です。", "무릎 하나의 내구도입니다.",
        "Puntos de vida de cada rodilla.", "Очки здоровья каждого колена.", "Pontos de vida de cada joelho.", "Πόντοι ζωής κάθε γονάτου.",
        "Trefferpunkte jedes Knies.", "Points de vie de chaque genou.", "Points de vie de chaque genou.", "Punkty życia każdego kolana.", "Очки здоров'я кожного коліна.";
    beta_hide_k: "Damage through the hide", "外皮透伤比例", "外皮透傷比例", "表皮を通る割合", "외피 관통 비율",
        "Daño a través de la piel", "Урон сквозь шкуру", "Dano através do couro", "Ζημιά μέσα από το δέρμα",
        "Schaden durch die Haut", "Dégâts à travers la peau", "Dégâts à travers la peau", "Obrażenia przez skórę", "Шкода крізь шкуру";
    beta_hide_k_help: "The share of a hit on its hide that counts.", "命中外皮时生效的伤害比例。", "命中外皮時生效的傷害比例。", "表皮への命中で有効になるダメージの割合です。", "외피에 명중했을 때 적용되는 피해 비율입니다.",
        "La parte de un impacto en la piel que cuenta.", "Доля попадания в шкуру, идущая в зачёт.", "A parte de um acerto no couro que conta.", "Το μερίδιο ενός χτυπήματος στο δέρμα που μετράει.",
        "Anteil eines Hauttreffers, der zählt.", "La part d'un impact sur la peau qui compte.", "La part d'un impact sur la peau qui compte.", "Liczona część trafienia w skórę.", "Частка влучання в шкуру, що зараховується.";
    beta_leg_k: "Leg hit to the knee", "腿部命中传至膝部", "腿部命中傳至膝部", "脚への命中が膝に届く割合", "다리 명중의 무릎 전달",
        "Impacto en pata a la rodilla", "Попадание в ногу доходит до колена", "Acerto na perna até o joelho", "Χτύπημα ποδιού στο γόνατο",
        "Beintreffer aufs Knie", "Impact à la patte vers le genou", "Impact à la patte vers le genou", "Trafienie w nogę do kolana", "Влучання в ногу до коліна";
    beta_leg_k_help: "The share of a hit on a leg that reaches its knee.", "命中腿部的伤害传到膝部的比例。", "命中腿部的傷害傳到膝部的比例。", "脚への命中のうち膝に届く割合です。", "다리에 명중한 피해 중 무릎에 전달되는 비율입니다.",
        "La parte de un impacto en una pata que llega a su rodilla.", "Доля попадания в ногу, достигающая колена.", "A parte de um acerto na perna que chega ao joelho.", "Το μερίδιο ενός χτυπήματος σε πόδι που φτάνει στο γόνατο.",
        "Anteil eines Beintreffers, der das Knie erreicht.", "La part d'un impact sur une patte qui atteint son genou.", "La part d'un impact sur une patte qui atteint son genou.", "Część trafienia w nogę docierająca do kolana.", "Частка влучання в ногу, що досягає коліна.";
    beta_eye_k: "Eye hits", "眼部命中倍率", "眼部命中倍率", "目への命中倍率", "눈 명중 배율",
        "Impactos en el ojo", "Попадания в глаз", "Acertos no olho", "Χτυπήματα στο μάτι",
        "Augentreffer", "Coups à l'œil", "Coups à l'œil", "Trafienia w oko", "Влучання в око";
    beta_eye_k_help: "Times a round in its eye.", "命中眼部时的伤害倍数。", "命中眼部時的傷害倍數。", "目に当たった弾の倍率です。", "눈에 맞은 탄의 배율입니다.",
        "Multiplica un proyectil en su ojo.", "Множитель урона снаряда в глаз.", "Multiplica um projétil no olho.", "Πολλαπλασιαστής για βλήμα στο μάτι.",
        "Vielfaches eines Geschosses ins Auge.", "Multiplicateur d'un projectile dans l'œil.", "Multiplicateur d'un projectile dans l'œil.", "Mnożnik pocisku trafiającego w oko.", "Множник снаряда, що влучив в око.";
    beta_heavy_dmg: "Counts in full from", "全额生效的伤害", "全額生效的傷害", "全て通るダメージ", "전부 적용되는 피해",
        "Cuenta entero desde", "Полный урон начиная с", "Conta por inteiro a partir de", "Μετράει ολόκληρο από",
        "Zählt voll ab", "Compte en entier à partir de", "Compte en entier à partir de", "Liczy się w całości od", "Повна шкода починаючи з";
    beta_heavy_dmg_help: "A round this hard or harder is not reduced by the hide.", "达到或超过此伤害的弹药不受外皮减免。", "達到或超過此傷害的彈藥不受外皮減免。", "この威力以上の弾は表皮で軽減されません。", "이 위력 이상의 탄은 외피에 감쇄되지 않습니다.",
        "La piel no reduce un proyectil de esta dureza o más.", "Шкура не ослабляет снаряд такой силы и выше.", "O couro não reduz um projétil desta força ou maior.", "Το δέρμα δεν μειώνει βλήμα τόσο ισχυρό ή ισχυρότερο.",
        "Ein so starkes oder stärkeres Geschoss wird von der Haut nicht gemindert.", "La peau ne réduit pas un projectile de cette force ou plus.", "La peau ne réduit pas un projectile de cette force ou plus.", "Skóra nie osłabia pocisku o tej lub większej sile.", "Шкура не послаблює снаряд такої сили й вище.";
    no_form: "The editor has no form for this file yet.", "编辑器暂时没有此文件的编辑表单。", "編輯器暫時沒有此檔案的編輯表單。", "エディターには、このファイルの編集フォームはまだありません。", "편집기에는 아직 이 파일의 편집 양식이 없습니다.",
        "El editor aún no tiene formulario para este archivo.", "В редакторе пока нет формы для этого файла.", "O editor ainda não tem formulário para este arquivo.", "Ο επεξεργαστής δεν έχει ακόμη φόρμα για αυτό το αρχείο.",
        "Für diese Datei hat der Editor noch kein Formular.", "L'éditeur n'a pas encore de formulaire pour ce fichier.", "L'éditeur n'a pas encore de formulaire pour ce fichier.", "Edytor nie ma jeszcze formularza dla tego pliku.", "Редактор поки не має форми для цього файлу.";
    add_more: "Add…", "添加…", "新增…", "追加…", "추가…",
        "Añadir…", "Добавить…", "Adicionar…", "Προσθήκη…",
        "Hinzufügen…", "Ajouter…", "Ajouter…", "Dodaj…", "Додати…";
    add_guns: "Guns", "枪械", "槍械", "銃", "총기",
        "Armas", "Оружие", "Armas", "Όπλα",
        "Waffen", "Armes", "Armes", "Broń", "Зброя";
    add_shields: "Shields", "盾牌", "盾牌", "シールド", "방패",
        "Escudos", "Щиты", "Escudos", "Ασπίδες",
        "Schilde", "Boucliers", "Boucliers", "Tarcze", "Щити";
    new_mod_more: "New mod…", "新建模组…", "新增模組…", "新規MOD…", "새 모드…",
        "Nuevo mod…", "Новый мод…", "Novo mod…", "Νέο mod…",
        "Neuer Mod…", "Nouveau mod…", "Nouveau mod…", "Nowy mod…", "Новий мод…";
    new_mod_title: "New mod", "新建模组", "新增模組", "新規MOD", "새 모드",
        "Nuevo mod", "Новый мод", "Novo mod", "Νέο mod",
        "Neuer Mod", "Nouveau mod", "Nouveau mod", "Nowy mod", "Новий мод";
    mod_name: "Mod name", "模组名称", "模組名稱", "MOD名", "모드 이름",
        "Nombre del mod", "Название мода", "Nome do mod", "Όνομα mod",
        "Mod-Name", "Nom du mod", "Nom du mod", "Nazwa moda", "Назва мода";
    empty_patch: "This patch changes nothing yet.", "此补丁尚未做任何更改。", "此修補檔尚未做任何變更。", "このパッチはまだ何も変更しません。", "이 패치는 아직 아무것도 변경하지 않습니다.",
        "Este parche aún no cambia nada.", "Этот патч пока ничего не меняет.", "Este patch ainda não muda nada.", "Αυτό το patch δεν αλλάζει ακόμη τίποτα.",
        "Dieser Patch ändert noch nichts.", "Ce patch ne change encore rien.", "Ce patch ne change encore rien.", "Ta łatka jeszcze niczego nie zmienia.", "Цей патч поки нічого не змінює.";
    skipped_patch: "The game skips this patch, as it cannot read it as one.", "游戏无法将此文件作为补丁读取，因此会跳过它。", "遊戲無法將此檔案當作修補檔讀取，因此會略過它。", "ゲームはこのファイルをパッチとして読み取れないため、読み飛ばします。", "게임이 이 파일을 패치로 읽을 수 없어 건너뜁니다.",
        "El juego omite este parche porque no puede leerlo como tal.", "Игра пропускает этот патч: не может прочитать его как патч.", "O jogo ignora este patch, pois não consegue lê-lo como um.", "Το παιχνίδι παραλείπει αυτό το patch, καθώς δεν μπορεί να το διαβάσει ως patch.",
        "Das Spiel überspringt diesen Patch, da es ihn nicht als solchen lesen kann.", "Le jeu ignore ce patch, faute de pouvoir le lire comme tel.", "Le jeu ignore ce patch, faute de pouvoir le lire comme tel.", "Gra pomija tę łatkę, bo nie może jej odczytać jako łatki.", "Гра пропускає цей патч, бо не може прочитати його як патч.";
    no_items: "None of your mods has anything to edit here. Press New mod… to make one.", "你的模组中没有可在此编辑的内容。按“新建模组…”来创建一个。", "你的模組中沒有可在此編輯的內容。按「新增模組…」來建立一個。", "ここで編集できる内容を持つMODがありません。「新規MOD…」を押して作成してください。", "여기에서 편집할 내용이 있는 모드가 없습니다. “새 모드…”를 눌러 만드세요.",
        "Ninguno de tus mods tiene algo que editar aquí. Pulsa Nuevo mod… para crear uno.", "Ни в одном из ваших модов нечего редактировать. Нажмите «Новый мод…», чтобы создать свой.", "Nenhum dos seus mods tem algo para editar aqui. Clique em Novo mod… para criar um.", "Κανένα από τα mod σας δεν έχει κάτι για επεξεργασία εδώ. Πατήστε Νέο mod… για να φτιάξετε ένα.",
        "Keiner deiner Mods hat hier etwas zu bearbeiten. Drücke „Neue Mod…“, um eine zu erstellen.", "Aucun de vos mods n'a quoi que ce soit à modifier ici. Appuyez sur Nouveau mod… pour en créer un.", "Aucun de vos mods n'a quoi que ce soit à modifier ici. Appuyez sur Nouveau mod… pour en créer un.", "Żaden z twoich modów nie ma tu nic do edycji. Naciśnij Nowy mod…, aby go utworzyć.", "Жоден з ваших модів не має що тут редагувати. Натисніть «Новий мод…», щоб створити свій.";
    nothing_matches: "Nothing matches the filter.", "没有符合筛选条件的项目。", "沒有符合篩選條件的項目。", "条件に合うものはありません。", "필터와 일치하는 항목이 없습니다.",
        "Nada coincide con el filtro.", "Ничего не подходит под фильтр.", "Nada corresponde ao filtro.", "Τίποτα δεν ταιριάζει με το φίλτρο.",
        "Nichts passt zum Filter.", "Rien ne correspond au filtre.", "Rien ne correspond au filtre.", "Nic nie pasuje do filtra.", "Нічого не відповідає фільтру.";
    pick_item: "Pick an item on the left.", "在左侧选择一个项目。", "在左側選擇一個項目。", "左の一覧から項目を選んでください。", "왼쪽에서 항목을 선택하세요.",
        "Elige un objeto a la izquierda.", "Выберите предмет слева.", "Escolha um item à esquerda.", "Διαλέξτε ένα αντικείμενο αριστερά.",
        "Wähle links einen Gegenstand.", "Choisissez un objet à gauche.", "Choisissez un objet à gauche.", "Wybierz przedmiot po lewej.", "Виберіть предмет ліворуч.";
    overwritten: "The mod was rebuilt or updated after your last save, so your changes are gone. Saving again keeps the new file as the original.", "上次保存后该模组被重新构建或更新，你的修改已丢失。再次保存时会把新文件当作原始文件。", "上次儲存後該模組被重新建置或更新，你的修改已遺失。再次儲存時會把新檔案當作原始檔案。", "前回の保存後にMODが再ビルドまたは更新されたため、変更は失われました。もう一度保存すると、新しいファイルが元のファイルになります。", "마지막 저장 후 모드가 다시 빌드되거나 업데이트되어 변경 사항이 사라졌습니다. 다시 저장하면 새 파일을 원본으로 유지합니다.",
        "El mod se recompiló o actualizó después de tu último guardado, así que tus cambios se han perdido. Al guardar de nuevo, el archivo nuevo queda como original.", "После вашего последнего сохранения мод пересобрали или обновили, поэтому ваши изменения пропали. При новом сохранении новый файл станет оригиналом.", "O mod foi recompilado ou atualizado depois do seu último salvamento, então suas alterações se perderam. Salvar de novo mantém o arquivo novo como original.", "Το mod δημιουργήθηκε ξανά ή ενημερώθηκε μετά την τελευταία αποθήκευση, οπότε οι αλλαγές σας χάθηκαν. Με νέα αποθήκευση, το νέο αρχείο γίνεται το πρωτότυπο.",
        "Der Mod wurde nach deinem letzten Speichern neu gebaut oder aktualisiert, deine Änderungen sind weg. Erneutes Speichern behält die neue Datei als Original.", "Le mod a été regénéré ou mis à jour après votre dernier enregistrement : vos modifications sont perdues. Enregistrer à nouveau garde le nouveau fichier comme original.", "Le mod a été regénéré ou mis à jour après votre dernier enregistrement : vos modifications sont perdues. Enregistrer à nouveau garde le nouveau fichier comme original.", "Mod przebudowano lub zaktualizowano po ostatnim zapisie, więc twoje zmiany przepadły. Ponowny zapis uzna nowy plik za oryginał.", "Після вашого останнього збереження мод перезібрали або оновили, тож ваші зміни зникли. Повторне збереження зробить новий файл оригіналом.";
    multiplayer: "In multiplayer everyone needs the same files, so share your edited mod with the people you play with.", "多人游戏要求所有人的文件一致，请把修改后的模组分享给一起玩的人。", "多人遊戲要求所有人的檔案一致，請把修改後的模組分享給一起玩的人。", "マルチプレイでは全員が同じファイルを必要とします。編集したMODは一緒に遊ぶ人と共有してください。", "멀티플레이에서는 모두 같은 파일이 필요하므로 편집한 모드를 함께 플레이하는 사람들과 공유하세요.",
        "En multijugador todos necesitan los mismos archivos, así que comparte tu mod editado con quienes juegues.", "В сетевой игре у всех должны быть одинаковые файлы, поэтому поделитесь изменённым модом с теми, с кем играете.", "No multijogador todos precisam dos mesmos arquivos, então compartilhe o mod editado com quem joga com você.", "Στο multiplayer όλοι χρειάζονται τα ίδια αρχεία, γι' αυτό μοιραστείτε το τροποποιημένο mod με τους συμπαίκτες σας.",
        "Im Mehrspielermodus braucht jeder dieselben Dateien, teile deinen bearbeiteten Mod also mit deinen Mitspielern.", "En multijoueur, tout le monde doit avoir les mêmes fichiers : partagez votre mod modifié avec vos coéquipiers.", "En multijoueur, tout le monde doit avoir les mêmes fichiers : partagez votre mod modifié avec vos coéquipiers.", "W grze wieloosobowej wszyscy muszą mieć te same pliki, więc udostępnij zmieniony mod współgraczom.", "У мережевій грі всім потрібні однакові файли, тож поділіться зміненим модом із тими, з ким граєте.";
    servo_strain: "Servo strain", "伺服负荷", "伺服負荷", "サーボ負荷", "서보 부하",
        "Esfuerzo de servos", "Нагрузка сервоприводов", "Esforço dos servos", "Καταπόνηση σερβό",
        "Servobelastung", "Fatigue des servos", "Fatigue des servos", "Przeciążenie serwomechanizmów", "Навантаження сервоприводів";
    badge_strain: "STRAIN", "负荷", "負荷", "負荷", "부하",
        "ESFUERZO", "НАГРУЗКА", "ESFORÇO", "ΚΑΤΑΠΟΝΗΣΗ",
        "BELASTUNG", "FATIGUE", "FATIGUE", "PRZECIĄŻENIE", "НАВАНТАЖЕННЯ";
    strain_bar_card: "BAR", "负荷槽", "負荷槽", "ゲージ", "게이지",
        "BARRA", "ШКАЛА", "BARRA", "ΜΠΑΡΑ",
        "LEISTE", "JAUGE", "JAUGE", "PASEK", "ШКАЛА";
    strain_moves_card: "MOVES", "招式", "招式", "技", "기술",
        "MOVIMIENTOS", "ПРИЁМЫ", "MOVIMENTOS", "ΚΙΝΗΣΕΙΣ",
        "MANÖVER", "MANŒUVRES", "MANŒUVRES", "MANEWRY", "ПРИЙОМИ";
    strain_move: "Move", "招式", "招式", "技", "기술",
        "Movimiento", "Приём", "Movimento", "Κίνηση",
        "Manöver", "Manœuvre", "Manœuvre", "Manewr", "Прийом";
    strain_cost: "Cost", "消耗", "消耗", "コスト", "소모량",
        "Coste", "Цена", "Custo", "Κόστος",
        "Kosten", "Coût", "Coût", "Koszt", "Ціна";
    strain_joints: "Joints", "关节", "關節", "関節", "관절",
        "Articulaciones", "Суставы", "Juntas", "Αρθρώσεις",
        "Gelenke", "Articulations", "Articulations", "Przeguby", "Суглоби";
    strain_rest: "Wait before draining", "下降前等待", "下降前等待", "回復までの待ち時間", "감소 전 대기",
        "Espera antes de vaciar", "Пауза перед спадом", "Espera antes de esvaziar", "Αναμονή πριν αδειάσει",
        "Wartezeit vor dem Abbau", "Attente avant vidage", "Attente avant vidage", "Zwłoka przed opróżnianiem", "Пауза перед спадом";
    strain_rest_help: "Seconds after a special move before the bar drains.", "特殊招式后，负荷槽开始下降前的秒数。", "特殊招式後，負荷槽開始下降前的秒數。", "特殊技の後、ゲージが下がり始めるまでの秒数。", "특수 기술 후 게이지가 줄기 시작할 때까지의 초.",
        "Segundos tras un movimiento especial antes de que la barra se vacíe.", "Секунды после спецприёма до начала спада шкалы.", "Segundos após um movimento especial antes de a barra esvaziar.", "Δευτερόλεπτα μετά από ειδική κίνηση πριν αρχίσει να αδειάζει η μπάρα.",
        "Sekunden nach einem Spezialmanöver, bevor die Leiste sinkt.", "Secondes après une manœuvre spéciale avant que la jauge se vide.", "Secondes après une manœuvre spéciale avant que la jauge se vide.", "Sekundy po manewrze specjalnym, zanim pasek zacznie opadać.", "Секунди після спецприйому до початку спаду шкали.";
    strain_drain: "Drain a second", "每秒下降", "每秒下降", "毎秒の回復量", "초당 감소량",
        "Vaciado por segundo", "Спад в секунду", "Esvaziamento por segundo", "Άδειασμα ανά δευτερόλεπτο",
        "Abbau pro Sekunde", "Vidage par seconde", "Vidage par seconde", "Opróżnianie na sekundę", "Спад за секунду";
    strain_drain_help: "How much of the bar drains each second.", "负荷槽每秒下降的比例。", "負荷槽每秒下降的比例。", "ゲージが1秒ごとに下がる割合。", "게이지가 초마다 줄어드는 비율.",
        "Cuánta barra se vacía cada segundo.", "Сколько шкалы убывает за секунду.", "Quanto da barra esvazia a cada segundo.", "Πόσο από τη μπάρα αδειάζει κάθε δευτερόλεπτο.",
        "Wie viel der Leiste pro Sekunde abgebaut wird.", "La part de la jauge vidée chaque seconde.", "La part de la jauge vidée chaque seconde.", "Ile paska ubywa w każdej sekundzie.", "Скільки шкали спадає щосекунди.";
    strain_unlock: "Unlocks at", "解锁阈值", "解鎖門檻", "ロック解除値", "잠금 해제 기준",
        "Se desbloquea en", "Разблокировка на", "Desbloqueia em", "Ξεκλειδώνει στο",
        "Entsperrt bei", "Déblocage à", "Déblocage à", "Odblokowanie przy", "Розблокування на";
    strain_unlock_help: "After the bar is full, special moves come back once it drains to this.", "负荷槽满后，降到此值时特殊招式恢复可用。", "負荷槽滿後，降到此值時特殊招式恢復可用。", "ゲージが満杯になった後、この値まで下がると特殊技が使えるようになります。", "게이지가 가득 찬 뒤 이 값까지 줄면 특수 기술을 다시 쓸 수 있습니다.",
        "Cuando la barra se llena, los movimientos especiales vuelven al vaciarse hasta aquí.", "После заполнения шкалы спецприёмы вернутся, когда она спадёт до этого значения.", "Depois que a barra enche, os movimentos especiais voltam quando ela baixa até aqui.", "Αφού γεμίσει η μπάρα, οι ειδικές κινήσεις επιστρέφουν όταν πέσει ως εδώ.",
        "Ist die Leiste voll, kehren Spezialmanöver zurück, sobald sie auf diesen Wert gesunken ist.", "Une fois la jauge pleine, les manœuvres spéciales reviennent quand elle redescend jusqu'ici.", "Une fois la jauge pleine, les manœuvres spéciales reviennent quand elle redescend jusqu'ici.", "Po zapełnieniu paska manewry specjalne wracają, gdy opadnie do tej wartości.", "Після заповнення шкали спецприйоми повернуться, коли вона спаде до цього значення.";
    strain_two_swords: "Two-sword cost multiplier", "双剑消耗倍率", "雙劍消耗倍率", "二刀流の消耗倍率", "쌍검 소모 배율",
        "Factor con dos espadas", "Множитель двух мечей", "Fator com duas espadas", "Συντελεστής 2 σπαθιών",
        "Faktor zwei Schwerter", "Facteur à deux épées", "Facteur à deux épées", "Mnożnik dwóch mieczy", "Множник двох мечів";
    strain_two_swords_help: "A special move's cost is multiplied by this with a sword in each hand.", "双手各持一剑时，特殊招式的消耗乘以此值。", "雙手各持一劍時，特殊招式的消耗乘以此值。", "両手に剣を持つと、特殊技の消耗にこの値が掛かります。", "양손에 검을 들면 특수 기술의 소모량에 이 값을 곱합니다.",
        "El coste de un movimiento especial se multiplica por esto con una espada en cada mano.", "Цена спецприёма умножается на это значение, когда в каждой руке по мечу.", "O custo de um movimento especial é multiplicado por isto com uma espada em cada mão.", "Το κόστος μιας ειδικής κίνησης πολλαπλασιάζεται με αυτό με ένα σπαθί σε κάθε χέρι.",
        "Die Kosten eines Spezialmanövers werden mit einem Schwert in jeder Hand hiermit multipliziert.", "Le coût d'une manœuvre spéciale est multiplié par cette valeur avec une épée dans chaque main.", "Le coût d'une manœuvre spéciale est multiplié par cette valeur avec une épée dans chaque main.", "Koszt manewru specjalnego jest mnożony przez tę wartość z mieczem w każdej ręce.", "Ціна спецприйому множиться на це значення, коли в кожній руці по мечу.";
    strain_noe: "NOE cost multiplier", "NOE 消耗倍率", "NOE 消耗倍率", "NOE 中の消耗倍率", "NOE 소모 배율",
        "Multiplicador en NOE", "Множитель цены в NOE", "Multiplicador em NOE", "Συντελεστής σε NOE",
        "Faktor in NOE", "Multiplicateur en NOE", "Multiplicateur en NOE", "Mnożnik w NOE", "Множник ціни в NOE";
    strain_noe_help: "A special move's cost is multiplied by this in NOE.", "NOE 中，特殊招式的消耗乘以此值。", "NOE 中，特殊招式的消耗乘以此值。", "NOE 中は、特殊技の消耗にこの値が掛かります。", "NOE 중에는 특수 기술의 소모량에 이 값을 곱합니다.",
        "El coste de un movimiento especial se multiplica por esto en NOE.", "Цена спецприёма в NOE умножается на это значение.", "O custo de um movimento especial é multiplicado por isto em NOE.", "Το κόστος μιας ειδικής κίνησης πολλαπλασιάζεται με αυτό σε NOE.",
        "Die Kosten eines Spezialmanövers werden in NOE hiermit multipliziert.", "Le coût d'une manœuvre spéciale est multiplié par cette valeur en NOE.", "Le coût d'une manœuvre spéciale est multiplié par cette valeur en NOE.", "Koszt manewru specjalnego w NOE jest mnożony przez tę wartość.", "Ціна спецприйому в NOE множиться на це значення.";
    strain_chip_hp: "Joint damage", "关节损伤", "關節損傷", "関節ダメージ", "관절 피해",
        "Daño articular", "Износ суставов", "Dano nas juntas", "Ζημιά αρθρώσεων",
        "Gelenkschaden", "Dégâts aux articulations", "Dégâts aux articulations", "Uszkodzenie przegubów", "Пошкодження суглобів";
    strain_chip_hp_help: "HP lost by each joint that the move filling the bar used.", "使负荷槽满的招式所用的每个关节损失的 HP。", "使負荷槽滿的招式所用的每個關節損失的 HP。", "ゲージを満杯にした技が使った各関節の失う HP。", "게이지를 가득 채운 기술이 사용한 각 관절이 잃는 HP.",
        "Vida que pierde cada articulación usada por el movimiento que llenó la barra.", "Здоровье, которое теряет каждый сустав, задействованный заполнившим шкалу приёмом.", "PV perdidos por cada junta usada pelo movimento que encheu a barra.", "Ζωή που χάνει κάθε άρθρωση που χρησιμοποίησε η κίνηση που γέμισε τη μπάρα.",
        "LP, die jedes vom füllenden Manöver genutzte Gelenk verliert.", "PV perdus par chaque articulation utilisée par la manœuvre qui a rempli la jauge.", "PV perdus par chaque articulation utilisée par la manœuvre qui a rempli la jauge.", "PŻ tracone przez każdy przegub użyty w manewrze, który zapełnił pasek.", "Здоров'я, яке втрачає кожен суглоб, задіяний прийомом, що заповнив шкалу.";
    strain_chip_floor: "Joint floor", "关节下限", "關節下限", "関節の下限", "관절 하한",
        "Mínimo articular", "Нижний предел сустава", "Piso da junta", "Ελάχιστο άρθρωσης",
        "Gelenk-Untergrenze", "Plancher d'articulation", "Plancher d'articulation", "Próg przegubu", "Нижня межа суглоба";
    strain_chip_floor_help: "The share of a joint's full HP that this damage never takes it below.", "此损伤不会让关节 HP 低于其上限的这一比例。", "此損傷不會讓關節 HP 低於其上限的這一比例。", "このダメージで関節の HP が最大値のこの割合を下回ることはありません。", "이 피해로 관절 HP가 최대치의 이 비율 아래로 내려가지 않습니다.",
        "La parte de la vida máxima de una articulación de la que este daño nunca la baja.", "Доля полного здоровья сустава, ниже которой этот урон не опускает.", "A parte da vida total de uma junta abaixo da qual este dano nunca a leva.", "Το μερίδιο της πλήρους ζωής μιας άρθρωσης κάτω από το οποίο η ζημιά αυτή δεν την ρίχνει ποτέ.",
        "Anteil der vollen Gelenk-LP, unter den dieser Schaden nie geht.", "La part des PV d'une articulation sous laquelle ces dégâts ne la font jamais descendre.", "La part des PV d'une articulation sous laquelle ces dégâts ne la font jamais descendre.", "Część pełnych PŻ przegubu, poniżej której te obrażenia go nie sprowadzą.", "Частка повного здоров'я суглоба, нижче якої ця шкода не опускає.";
    move_lunge: "Lunge", "突刺", "突刺", "突進斬り", "돌진 베기",
        "Embestida", "Выпад", "Investida", "Εφόρμηση",
        "Ausfall", "Fente", "Fente", "Wypad", "Випад";
    move_lunge_input: "double tap + sword", "双击方向 + 剑", "雙擊方向 + 劍", "方向2度押し + 剣", "방향 두 번 + 검",
        "doble toque + espada", "двойное нажатие + меч", "toque duplo + espada", "διπλό πάτημα + σπαθί",
        "Doppeltippen + Schwert", "double appui + épée", "double appui + épée", "podwójne wciśnięcie + miecz", "подвійне натискання + меч";
    move_noe_pivot_cut: "NOE pivot cut", "NOE 回身斩", "NOE 迴身斬", "NOE ピボット斬り", "NOE 피벗 베기",
        "Corte con pivote NOE", "Разворотный удар NOE", "Corte giratório NOE", "Κόψιμο με περιστροφή NOE",
        "NOE-Drehschnitt", "Coupe pivot NOE", "Coupe pivot NOE", "Cięcie z obrotem NOE", "Розворотний удар NOE";
    move_noe_pivot_cut_input: "NOE Q+D / A+E + sword", "NOE 中 Q+D / A+E + 剑", "NOE 中 Q+D / A+E + 劍", "NOE 中に Q+D / A+E + 剣", "NOE 중 Q+D / A+E + 검",
        "NOE Q+D / A+E + espada", "NOE Q+D / A+E + меч", "NOE Q+D / A+E + espada", "NOE Q+D / A+E + σπαθί",
        "NOE Q+D / A+E + Schwert", "NOE Q+D / A+E + épée", "NOE Q+D / A+E + épée", "NOE Q+D / A+E + miecz", "NOE Q+D / A+E + меч";
    move_slash_360: "360 slash", "360 度斩", "360 度斬", "360度斬り", "360도 베기",
        "Tajo de 360", "Круговой удар", "Corte 360", "Κόψιμο 360",
        "360-Grad-Hieb", "Coupe à 360", "Coupe à 360", "Cięcie 360", "Круговий удар";
    move_slash_360_input: "Q+E on the feet", "地面上 Q+E", "地面上 Q+E", "地上で Q+E", "지상에서 Q+E",
        "Q+E a pie", "Q+E на ногах", "Q+E em pé", "Q+E στα πόδια",
        "Q+E auf den Füßen", "Q+E au sol sur pieds", "Q+E au sol sur pieds", "Q+E na nogach", "Q+E на ногах";
    move_vault_ground: "Ground vault", "地面翻越斩", "地面翻越斬", "地上ヴォルト", "지상 도약 베기",
        "Salto de suelo", "Наземный прыжок", "Salto do chão", "Άλμα εδάφους",
        "Bodensprung", "Bond au sol", "Bond au sol", "Przeskok z ziemi", "Наземний перестриб";
    move_vault_ground_input: "Q+D / A+E on the ground", "地面上 Q+D / A+E", "地面上 Q+D / A+E", "地上で Q+D / A+E", "지상에서 Q+D / A+E",
        "Q+D / A+E en el suelo", "Q+D / A+E на земле", "Q+D / A+E no chão", "Q+D / A+E στο έδαφος",
        "Q+D / A+E am Boden", "Q+D / A+E au sol", "Q+D / A+E au sol", "Q+D / A+E na ziemi", "Q+D / A+E на землі";
    move_vault: "Vault", "翻越斩", "翻越斬", "ヴォルト", "도약 베기",
        "Salto lateral", "Перемахивание", "Salto", "Υπερπήδηση",
        "Überschlag", "Voltige", "Voltige", "Przeskok", "Перестриб";
    move_vault_input: "Q+D / A+E off NOE", "非 NOE 时 Q+D / A+E", "非 NOE 時 Q+D / A+E", "NOE 以外で Q+D / A+E", "NOE가 아닐 때 Q+D / A+E",
        "Q+D / A+E saliendo de NOE", "Q+D / A+E из NOE", "Q+D / A+E saindo do NOE", "Q+D / A+E βγαίνοντας από NOE",
        "Q+D / A+E aus NOE", "Q+D / A+E en sortie de NOE", "Q+D / A+E en sortie de NOE", "Q+D / A+E z NOE", "Q+D / A+E з NOE";
    move_vault_air_input: "Q+D / A+E off the feet", "空中 Q+D / A+E", "空中 Q+D / A+E", "空中で Q+D / A+E", "공중에서 Q+D / A+E",
        "Q+D / A+E fuera de los pies", "Q+D / A+E в отрыве от земли", "Q+D / A+E fora do chão", "Q+D / A+E χωρίς πόδια στο έδαφος",
        "Q+D / A+E ohne Bodenkontakt", "Q+D / A+E pieds décollés", "Q+D / A+E pieds décollés", "Q+D / A+E w oderwaniu od ziemi", "Q+D / A+E у відриві від землі";
    move_flurry: "Flurry", "乱舞", "亂舞", "乱舞", "난무",
        "Ráfaga", "Шквал", "Rajada", "Καταιγισμός",
        "Hiebfolge", "Rafale de coups", "Rafale de coups", "Nawałnica", "Шквал";
    move_flurry_input: "Q Q / E E + sword", "Q Q / E E + 剑", "Q Q / E E + 劍", "Q Q / E E + 剣", "Q Q / E E + 검",
        "Q Q / E E + espada", "Q Q / E E + меч", "Q Q / E E + espada", "Q Q / E E + σπαθί",
        "Q Q / E E + Schwert", "Q Q / E E + épée", "Q Q / E E + épée", "Q Q / E E + miecz", "Q Q / E E + меч";
    move_spin: "Spin", "回旋斩", "迴旋斬", "回転斬り", "회전 베기",
        "Giro", "Вращение", "Giro", "Περιδίνηση",
        "Wirbel", "Vrille", "Vrille", "Wirowanie", "Обертання";
    move_spin_input: "Q+E off the feet or in NOE", "空中或 NOE 中 Q+E", "空中或 NOE 中 Q+E", "空中か NOE 中に Q+E", "공중 또는 NOE 중 Q+E",
        "Q+E fuera de los pies o en NOE", "Q+E в отрыве от земли или в NOE", "Q+E fora do chão ou em NOE", "Q+E χωρίς πόδια στο έδαφος ή σε NOE",
        "Q+E ohne Bodenkontakt oder in NOE", "Q+E pieds décollés ou en NOE", "Q+E pieds décollés ou en NOE", "Q+E w oderwaniu od ziemi lub w NOE", "Q+E у відриві від землі або в NOE";
    move_spin_air_input: "Q+E off the feet", "空中 Q+E", "空中 Q+E", "空中で Q+E", "공중에서 Q+E",
        "Q+E fuera de los pies", "Q+E в отрыве от земли", "Q+E fora do chão", "Q+E χωρίς πόδια στο έδαφος",
        "Q+E ohne Bodenkontakt", "Q+E pieds décollés", "Q+E pieds décollés", "Q+E w oderwaniu od ziemi", "Q+E у відриві від землі";
    move_plunge: "Plunge", "下刺", "下刺", "急降下突き", "급강하 찌르기",
        "Picado", "Пикирующий удар", "Mergulho", "Βουτιά",
        "Sturzstoß", "Plongeon", "Plongeon", "Pikowanie", "Пікірування";
    move_plunge_input: "Alt+C from jump", "跳跃中 Alt+C", "跳躍中 Alt+C", "ジャンプ中に Alt+C", "점프 중 Alt+C",
        "Alt+C desde un salto", "Alt+C из прыжка", "Alt+C a partir de um salto", "Alt+C από άλμα",
        "Alt+C aus dem Sprung", "Alt+C depuis un saut", "Alt+C depuis un saut", "Alt+C ze skoku", "Alt+C зі стрибка";
    move_noe_spin: "NOE spin", "NOE 回旋斩", "NOE 迴旋斬", "NOE 回転斬り", "NOE 회전 베기",
        "Giro en NOE", "Вращение в NOE", "Giro NOE", "Περιδίνηση NOE",
        "NOE-Wirbel", "Vrille NOE", "Vrille NOE", "Wirowanie NOE", "Обертання NOE";
    move_noe_spin_input: "Q+E in NOE", "NOE 中 Q+E", "NOE 中 Q+E", "NOE 中に Q+E", "NOE 중 Q+E",
        "Q+E en NOE", "Q+E в NOE", "Q+E em NOE", "Q+E σε NOE",
        "Q+E in NOE", "Q+E en NOE", "Q+E en NOE", "Q+E w NOE", "Q+E в NOE";
    move_drill: "Drill", "钻斩", "鑽斬", "ドリル", "드릴",
        "Taladro", "Бур", "Broca", "Τρυπάνι",
        "Bohrer", "Vrille foreuse", "Vrille foreuse", "Świder", "Бур";
    move_drill_input: "--old-spin only", "仅限 --old-spin", "僅限 --old-spin", "--old-spin のみ", "--old-spin 전용",
        "solo con --old-spin", "только с --old-spin", "só com --old-spin", "μόνο με --old-spin",
        "nur --old-spin", "--old-spin seulement", "--old-spin seulement", "tylko --old-spin", "лише --old-spin";
    joints_arms: "Arms", "手臂", "手臂", "腕", "팔",
        "Brazos", "Руки", "Braços", "Βραχίονες",
        "Arme", "Bras", "Bras", "Ramiona", "Руки";
    joints_legs: "Legs", "腿部", "腿部", "脚", "다리",
        "Patas", "Ноги", "Pernas", "Πόδια",
        "Beine", "Pattes", "Pattes", "Nogi", "Ноги";
    joints_both: "Both", "两者", "兩者", "両方", "둘 다",
        "Ambos", "Оба", "Ambos", "Και τα δύο",
        "Beide", "Les deux", "Les deux", "Oba", "Обидва";
    joints_none: "None", "无", "無", "なし", "없음",
        "Ninguno", "Нет", "Nenhum", "Κανένα",
        "Keines", "Aucun", "Aucun", "Brak", "Немає";
    strain_footer: "Only what you change is saved. Only your own machine uses these values.", "只保存你修改的内容。这些数值只用于你自己的机体。", "只儲存你修改的內容。這些數值只用於你自己的機體。", "変更した内容だけが保存されます。この値は自分の機体にだけ使われます。", "변경한 값만 저장됩니다. 이 값은 자신의 기체에만 적용됩니다.",
        "Solo se guarda lo que cambias. Solo tu propia máquina usa estos valores.", "Сохраняется только изменённое. Эти значения использует лишь ваша машина.", "Só o que você muda é salvo. Só a sua máquina usa estes valores.", "Αποθηκεύονται μόνο όσα αλλάζετε. Μόνο το δικό σας μηχάνημα χρησιμοποιεί αυτές τις τιμές.",
        "Nur Geändertes wird gespeichert. Nur deine eigene Maschine nutzt diese Werte.", "Seuls vos changements sont enregistrés. Seule votre machine utilise ces valeurs.", "Seuls vos changements sont enregistrés. Seule votre machine utilise ces valeurs.", "Zapisywane jest tylko to, co zmienisz. Tych wartości używa tylko twoja maszyna.", "Зберігається лише змінене. Ці значення використовує тільки ваша машина.";
    shield_card: "SHIELD", "盾牌", "盾牌", "シールド", "방패",
        "ESCUDO", "ЩИТ", "ESCUDO", "ΑΣΠΙΔΑ",
        "SCHILD", "BOUCLIER", "BOUCLIER", "TARCZA", "ЩИТ";
    firepower: "FIREPOWER", "火力", "火力", "火力", "화력",
        "POTENCIA DE FUEGO", "ОГНЕВАЯ МОЩЬ", "PODER DE FOGO", "ΙΣΧΥΣ ΠΥΡΟΣ",
        "FEUERKRAFT", "PUISSANCE DE FEU", "PUISSANCE DE FEU", "SIŁA OGNIA", "ВОГНЕВА МІЦЬ";
    ammo: "AMMO", "弹药", "彈藥", "弾薬", "탄약",
        "MUNICIÓN", "БОЕПРИПАСЫ", "MUNIÇÃO", "ΠΥΡΟΜΑΧΙΚΑ",
        "MUNITION", "MUNITIONS", "MUNITIONS", "AMUNICJA", "БОЄПРИПАСИ";
    handling: "HANDLING", "操控", "操控", "操作性", "조작성",
        "MANEJO", "УПРАВЛЯЕМОСТЬ", "MANUSEIO", "ΧΕΙΡΙΣΜΟΣ",
        "HANDHABUNG", "MANIABILITÉ", "MANIABILITÉ", "OBSŁUGA", "КЕРОВАНІСТЬ";
    fire_control_card: "FIRE CONTROL", "射击控制", "射擊控制", "射撃管制", "사격 제어",
        "CONTROL DE TIRO", "УПРАВЛЕНИЕ ОГНЁМ", "CONTROLE DE TIRO", "ΕΛΕΓΧΟΣ ΒΟΛΗΣ",
        "FEUERLEITUNG", "CONDUITE DE TIR", "CONDUITE DE TIR", "KONTROLA OGNIA", "КЕРУВАННЯ ВОГНЕМ";
    calibre: "Calibre", "口径", "口徑", "口径表示", "구경",
        "Calibre", "Калибр", "Calibre", "Διαμέτρημα",
        "Kaliber", "Calibre", "Calibre", "Kaliber", "Калібр";
    calibre_help: "What the LORE HUD shows for this gun: 57 shows 57mm, or type up to 8 characters such as .50 CAL. Game version 0.7.8 or newer; without it the HUD shows 36mm.", "LORE 平视显示器上显示的口径：输入 57 显示 57mm，或输入最多 8 个字符，如 .50 CAL。需要游戏版本 0.7.8 或更新；留空则显示 36mm。", "LORE 抬頭顯示器上顯示的口徑：輸入 57 顯示 57mm，或輸入最多 8 個字元，如 .50 CAL。需要遊戲版本 0.7.8 或更新；留空則顯示 36mm。", "LORE HUD に表示される口径。57 なら 57mm、または .50 CAL のように最大8文字。ゲームバージョン 0.7.8 以降が必要。空欄なら 36mm と表示されます。", "LORE HUD에 표시되는 구경입니다. 57을 입력하면 57mm로 표시되며, .50 CAL처럼 최대 8자의 문자를 입력할 수 있습니다. 게임 버전 0.7.8 이상이 필요하며, 없으면 HUD에 36mm로 표시됩니다.",
        "Lo que muestra el HUD LORE para esta arma: 57 muestra 57mm, o escribe hasta 8 caracteres como .50 CAL. Versión 0.7.8 del juego o posterior; sin él el HUD muestra 36mm.", "Что показывает HUD LORE для этого оружия: 57 даёт 57mm, или введите до 8 символов, например .50 CAL. Нужна версия игры 0.7.8 или новее; без значения HUD показывает 36mm.", "O que o HUD LORE mostra para esta arma: 57 exibe 57mm, ou digite até 8 caracteres, como .50 CAL. Versão 0.7.8 do jogo ou mais recente; sem isso o HUD mostra 36mm.", "Τι δείχνει το LORE HUD για αυτό το όπλο: το 57 δείχνει 57mm, ή γράψτε έως 8 χαρακτήρες, π.χ. .50 CAL. Έκδοση παιχνιδιού 0.7.8 ή νεότερη· χωρίς τιμή το HUD δείχνει 36mm.",
        "Was das LORE-HUD für diese Waffe zeigt: 57 zeigt 57mm, oder gib bis zu 8 Zeichen ein, etwa .50 CAL. Ab Spielversion 0.7.8; ohne Angabe zeigt das HUD 36mm.", "Ce que le HUD LORE affiche pour cette arme : 57 affiche 57mm, ou saisissez jusqu'à 8 caractères comme .50 CAL. Version 0.7.8 ou plus récente ; sans valeur, le HUD affiche 36mm.", "Ce que le HUD LORE affiche pour cette arme : 57 affiche 57mm, ou saisissez jusqu'à 8 caractères comme .50 CAL. Version 0.7.8 ou plus récente; sans valeur, le HUD affiche 36mm.", "Co pokazuje HUD LORE dla tej broni: 57 daje 57mm, albo wpisz do 8 znaków, np. .50 CAL. Gra 0.7.8 lub nowsza; bez wartości HUD pokazuje 36mm.", "Що показує HUD LORE для цієї зброї: 57 дає 57mm, або введіть до 8 символів, наприклад .50 CAL. Потрібна версія гри 0.7.8 або новіша; без значення HUD показує 36mm.";
    positioning_card: "POSITIONING", "持握位置", "持握位置", "構え位置", "파지 위치",
        "POSICIÓN", "ПОЛОЖЕНИЕ", "POSICIONAMENTO", "ΤΟΠΟΘΕΤΗΣΗ",
        "HALTUNG", "PRISE EN MAIN", "PRISE EN MAIN", "POZYCJONOWANIE", "РОЗТАШУВАННЯ";
    positioning_note: "Where the hands and the butt go on a two-handed gun, in the model's units. Leave a point at default and the game holds the gun the way the Type 87 Support is held. Needs game version 0.7.8 for two_palm and the butt to take effect.", "双手枪械上双手与枪托的位置，单位与模型一致。保持默认时，游戏按 87 式支援炮的持握方式持枪。two_palm 和枪托需要游戏版本 0.7.8。", "雙手槍械上雙手與槍托的位置，單位與模型一致。保持預設時，遊戲依 87 式支援炮的持握方式持槍。two_palm 和槍托需要遊戲版本 0.7.8。", "両手持ちの銃で、手と銃床が来る位置（モデルの単位）。既定のままなら、87式支援砲と同じ持ち方になります。two_palm と銃床にはゲームバージョン 0.7.8 が必要です。", "양손 총기에서 손과 개머리판이 놓이는 위치(모델 단위)입니다. 기본값으로 두면 게임은 87식 지원포처럼 총을 듭니다. two_palm과 개머리판이 적용되려면 게임 버전 0.7.8이 필요합니다.",
        "Dónde van las manos y la culata en un arma a dos manos, en unidades del modelo. Si dejas un punto por defecto, el juego sostiene el arma como el Type 87 Support. two_palm y la culata requieren la versión 0.7.8 del juego.", "Где находятся руки и приклад на двуручном оружии, в единицах модели. Если оставить точку по умолчанию, игра держит оружие так же, как Type 87 Support. Для two_palm и приклада нужна версия игры 0.7.8.", "Onde ficam as mãos e a coronha em uma arma de duas mãos, nas unidades do modelo. Deixando um ponto no padrão, o jogo segura a arma como o Type 87 Support. two_palm e a coronha exigem a versão 0.7.8 do jogo.", "Πού μπαίνουν τα χέρια και ο υποκόπανος σε όπλο δύο χεριών, στις μονάδες του μοντέλου. Με την προεπιλογή, το παιχνίδι κρατά το όπλο όπως το Type 87 Support. Το two_palm και ο υποκόπανος απαιτούν έκδοση 0.7.8.",
        "Wo Hände und Kolben bei einer zweihändigen Waffe liegen, in Modelleinheiten. Mit Standardwert hält das Spiel die Waffe wie den Type 87 Support. two_palm und Kolben benötigen Spielversion 0.7.8.", "Position des mains et de la crosse sur une arme à deux mains, en unités du modèle. Par défaut, le jeu tient l'arme comme le Type 87 Support. two_palm et la crosse nécessitent la version 0.7.8.", "Position des mains et de la crosse sur une arme à deux mains, en unités du modèle. Par défaut, le jeu tient l'arme comme le Type 87 Support. two_palm et la crosse nécessitent la version 0.7.8.", "Gdzie na broni dwuręcznej trafiają dłonie i kolba, w jednostkach modelu. Przy wartości domyślnej gra trzyma broń jak Type 87 Support. two_palm i kolba wymagają gry 0.7.8.", "Де на дворучній зброї розташовані руки й приклад, в одиницях моделі. Якщо лишити типову точку, гра тримає зброю як Type 87 Support. Для two_palm і приклада потрібна версія 0.7.8.";
    point_two_palm: "Left palm", "左掌", "左掌", "左手のひら", "왼손바닥",
        "Palma izquierda", "Левая ладонь", "Palma esquerda", "Αριστερή παλάμη",
        "Linke Handfläche", "Paume gauche", "Paume gauche", "Lewa dłoń (spód)", "Ліва долоня";
    point_two_palm_help: "two_palm: where the left palm meets the gun's underside. Used before the support point.", "two_palm：左掌接触枪身下侧的位置，优先于支撑点使用。", "two_palm：左掌接觸槍身下側的位置，優先於支撐點使用。", "two_palm：左手のひらが銃の下面に触れる位置。支持点より先に使われます。", "two_palm: 왼손바닥이 총기 아래쪽에 닿는 위치입니다. 지지점보다 먼저 사용됩니다.",
        "two_palm: donde la palma izquierda toca la parte inferior del arma. Se usa antes que el punto de apoyo.", "two_palm: где левая ладонь касается нижней части оружия. Имеет приоритет над точкой опоры.", "two_palm: onde a palma esquerda encontra a parte de baixo da arma. Tem prioridade sobre o ponto de apoio.", "two_palm: όπου η αριστερή παλάμη ακουμπά το κάτω μέρος του όπλου. Χρησιμοποιείται πριν από το σημείο στήριξης.",
        "two_palm: wo die linke Handfläche die Unterseite der Waffe berührt. Hat Vorrang vor dem Stützpunkt.", "two_palm : là où la paume gauche touche le dessous de l'arme. Prioritaire sur le point d'appui.", "two_palm : là où la paume gauche touche le dessous de l'arme. Prioritaire sur le point d'appui.", "two_palm: miejsce, gdzie lewa dłoń dotyka spodu broni. Używane przed punktem podparcia.", "two_palm: де ліва долоня торкається низу зброї. Має пріоритет над точкою опори.";
    point_two_support: "Left hand", "左手", "左手", "左手", "왼손",
        "Mano izquierda", "Левая рука", "Mão esquerda", "Αριστερό χέρι",
        "Linke Hand", "Main gauche", "Main gauche", "Lewa ręka", "Ліва рука";
    point_two_support_help: "two_support: the left hand's place under the gun.", "two_support：左手在枪身下方的位置。", "two_support：左手在槍身下方的位置。", "two_support：銃の下での左手の位置。", "two_support: 총기 아래에서 왼손이 놓이는 위치입니다.",
        "two_support: el lugar de la mano izquierda bajo el arma.", "two_support: место левой руки под оружием.", "two_support: o lugar da mão esquerda sob a arma.", "two_support: η θέση του αριστερού χεριού κάτω από το όπλο.",
        "two_support: Platz der linken Hand unter der Waffe.", "two_support : la place de la main gauche sous l'arme.", "two_support : la place de la main gauche sous l'arme.", "two_support: miejsce lewej ręki pod bronią.", "two_support: місце лівої руки під зброєю.";
    point_two_butt: "Butt", "枪托", "槍托", "銃床", "개머리판",
        "Culata", "Приклад", "Coronha", "Υποκόπανος",
        "Kolben", "Crosse", "Crosse", "Kolba", "Приклад";
    point_two_butt_help: "two_butt: the middle of the butt. It moves the whole hold: a higher butt holds the gun lower, a butt further back holds it further forward.", "two_butt：枪托中心。它会移动整个持握：枪托越高，枪越低；枪托越靠后，枪越靠前。", "two_butt：槍托中心。它會移動整個持握：槍托越高，槍越低；槍托越靠後，槍越靠前。", "two_butt：銃床の中心。持ち方全体が動きます。高くすると銃は低く、後ろにすると前に出ます。", "two_butt: 개머리판의 중앙입니다. 파지 전체가 움직입니다. 개머리판이 높을수록 총이 낮아지고, 뒤로 갈수록 총이 앞으로 나옵니다.",
        "two_butt: el centro de la culata. Mueve todo el agarre: una culata más alta baja el arma; una más atrás la adelanta.", "two_butt: середина приклада. Сдвигает всю стойку: чем выше приклад, тем ниже оружие; чем дальше назад, тем дальше вперёд оружие.", "two_butt: o meio da coronha. Move toda a empunhadura: coronha mais alta abaixa a arma; mais para trás leva a arma à frente.", "two_butt: το μέσο του υποκόπανου. Μετακινεί όλο το κράτημα: ψηλότερος υποκόπανος κατεβάζει το όπλο, πιο πίσω το φέρνει πιο μπροστά.",
        "two_butt: die Mitte des Kolbens. Verschiebt die ganze Haltung: höherer Kolben senkt die Waffe, weiter hinten hält sie weiter vorn.", "two_butt : le milieu de la crosse. Déplace toute la prise : plus la crosse est haute, plus l'arme est basse ; plus elle est reculée, plus l'arme est avancée.", "two_butt : le milieu de la crosse. Déplace toute la prise : plus la crosse est haute, plus l'arme est basse; plus elle est reculée, plus l'arme est avancée.", "two_butt: środek kolby. Przesuwa cały chwyt: wyższa kolba obniża broń, bardziej cofnięta wysuwa ją do przodu.", "two_butt: середина приклада. Зміщує весь хват: вищий приклад опускає зброю, відсунутий назад — виносить її вперед.";
    sounds_card: "SOUNDS", "音效", "音效", "サウンド", "사운드",
        "SONIDOS", "ЗВУКИ", "SONS", "ΗΧΟΙ",
        "SOUNDS", "SONS", "SONS", "DŹWIĘKI", "ЗВУКИ";
    save_item_hover: "Write the changes into the mod", "将修改写入模组", "將修改寫入模組", "変更をMODに書き込みます", "변경 사항을 모드에 씁니다",
        "Escribir los cambios en el mod", "Записать изменения в мод", "Gravar as alterações no mod", "Εγγραφή των αλλαγών στο mod",
        "Änderungen in den Mod schreiben", "Écrire les modifications dans le mod", "Écrire les modifications dans le mod", "Zapisz zmiany w modzie", "Записати зміни в мод";
    discard: "Discard changes", "放弃修改", "捨棄修改", "変更を破棄", "변경 사항 버리기",
        "Descartar cambios", "Отменить изменения", "Descartar alterações", "Απόρριψη αλλαγών",
        "Änderungen verwerfen", "Annuler les modifications", "Annuler les modifications", "Odrzuć zmiany", "Відкинути зміни";
    restore: "Restore original", "恢复原始文件", "復原原始檔案", "オリジナルに戻す", "원본 복원",
        "Restaurar original", "Восстановить оригинал", "Restaurar original", "Επαναφορά πρωτοτύπου",
        "Original wiederherstellen", "Restaurer l'original", "Restaurer l'original", "Przywróć oryginał", "Відновити оригінал";
    restore_hover: "Put the file back as it was before your first save, or at your new default", "将文件恢复到首次保存之前的状态，或你设定的新默认值", "將檔案復原到首次儲存之前的狀態，或你設定的新預設值", "最初に保存する前の状態、または新しいデフォルトにファイルを戻します", "처음 저장하기 전 상태 또는 새 기본값으로 파일을 되돌립니다",
        "Dejar el archivo como estaba antes del primer guardado, o en tu nuevo valor por defecto", "Вернуть файл к состоянию до первого сохранения или к вашему новому значению по умолчанию", "Deixar o arquivo como antes do primeiro salvamento, ou no seu novo padrão", "Επαναφορά του αρχείου όπως ήταν πριν την πρώτη αποθήκευση ή στη νέα σας προεπιλογή",
        "Die Datei auf den Stand vor dem ersten Speichern oder auf deinen neuen Standard zurücksetzen", "Remettre le fichier tel qu'avant votre premier enregistrement, ou à votre nouvelle valeur par défaut", "Remettre le fichier tel qu'avant votre premier enregistrement, ou à votre nouvelle valeur par défaut", "Przywróć plik do stanu sprzed pierwszego zapisu lub do nowej wartości domyślnej", "Повернути файл до стану перед першим збереженням або до нового типового значення";
    overwrite_defaults: "Overwrite defaults", "覆盖默认值", "覆蓋預設值", "デフォルトを上書き", "기본값 덮어쓰기",
        "Sobrescribir predeterminados", "Перезаписать значения по умолчанию", "Sobrescrever padrões", "Αντικατάσταση προεπιλογών",
        "Standardwerte überschreiben", "Remplacer les valeurs par défaut", "Remplacer les valeurs par défaut", "Nadpisz domyślne", "Перезаписати типові";
    overwrite_hover: "Save your modified values as the new default for Restore original", "将修改后的数值保存为新的默认值，供“恢复原始文件”使用", "將修改後的數值儲存為新的預設值，供「復原原始檔案」使用", "変更した値を「オリジナルに戻す」で使う新しいデフォルトとして保存します", "수정한 값을 '원본 복원'의 새 기본값으로 저장합니다",
        "Guardar tus valores como el nuevo predeterminado de Restaurar original", "Сохранить ваши значения как новые значения по умолчанию для «Восстановить оригинал»", "Salvar seus valores como o novo padrão de Restaurar original", "Αποθήκευση των τιμών σας ως νέας προεπιλογής για την Επαναφορά πρωτοτύπου",
        "Deine Werte als neuen Standard für „Original wiederherstellen“ speichern", "Enregistrer vos valeurs comme nouvelle référence pour Restaurer l'original", "Enregistrer vos valeurs comme nouvelle référence pour Restaurer l'original", "Zapisz twoje wartości jako nowe domyślne dla „Przywróć oryginał”", "Зберегти ваші значення як нові типові для «Відновити оригінал»";
    overwrite_warning: "This saves your modified values as the new default. From now on, Restore original brings back these values instead of the ones from before your edits. Settings marked “default” still use the game's own values.", "这会将你修改后的数值保存为新的默认值。今后“恢复原始文件”会恢复到这些数值，而不是修改前的数值。标记为“默认”的设置仍使用游戏自带的数值。", "這會將你修改後的數值儲存為新的預設值。今後「復原原始檔案」會復原到這些數值，而不是修改前的數值。標記為「預設」的設定仍使用遊戲內建的數值。", "変更した値を新しいデフォルトとして保存します。今後「オリジナルに戻す」では、編集前の値ではなくこの値に戻ります。「デフォルト」と表示される設定は、引き続きゲーム本来の値を使います。", "수정한 값을 새 기본값으로 저장합니다. 이제부터 '원본 복원'은 수정 전 값이 아닌 이 값으로 되돌립니다. '기본'으로 표시된 설정은 계속 게임 자체 값을 사용합니다.",
        "Esto guarda tus valores como los nuevos predeterminados. A partir de ahora, Restaurar original recupera estos valores en lugar de los anteriores a tus ediciones. Los ajustes marcados como «por defecto» siguen usando los valores del juego.", "Ваши значения будут сохранены как новые значения по умолчанию. Теперь «Восстановить оригинал» будет возвращать их, а не значения до ваших правок. Параметры с пометкой «по умолчанию» по-прежнему используют значения игры.", "Isto salva seus valores como o novo padrão. A partir de agora, Restaurar original recupera estes valores em vez dos anteriores às suas edições. Ajustes marcados como “padrão” continuam usando os valores do jogo.", "Οι τιμές σας αποθηκεύονται ως νέα προεπιλογή. Από εδώ και πέρα η Επαναφορά πρωτοτύπου φέρνει αυτές και όχι τις τιμές πριν από τις αλλαγές σας. Όσες ρυθμίσεις λένε «προεπιλογή» χρησιμοποιούν ακόμη τις τιμές του παιχνιδιού.",
        "Deine Werte werden als neuer Standard gespeichert. Ab jetzt stellt „Original wiederherstellen“ diese Werte her statt derjenigen vor deinen Änderungen. Mit „Standard“ markierte Einstellungen nutzen weiter die Spielwerte.", "Vos valeurs deviennent la nouvelle référence. Désormais, Restaurer l'original rétablit ces valeurs et non celles d'avant vos modifications. Les réglages marqués « par défaut » utilisent toujours les valeurs du jeu.", "Vos valeurs deviennent la nouvelle référence. Désormais, Restaurer l'original rétablit ces valeurs et non celles d'avant vos modifications. Les réglages marqués « par défaut » utilisent toujours les valeurs du jeu.", "Twoje wartości staną się nowymi domyślnymi. Od teraz „Przywróć oryginał” przywraca je zamiast wartości sprzed edycji. Ustawienia oznaczone jako „domyślne” nadal używają wartości gry.", "Ваші значення стануть новими типовими. Відтепер «Відновити оригінал» повертає їх, а не значення до ваших правок. Параметри з позначкою «типово» й далі використовують значення гри.";
    restore_warning: "Your changes to this item are discarded, saved or not, and so are the sounds you added to it.", "你对此项目所做的修改（无论是否已保存）以及为它添加的音效都将被丢弃。", "你對此項目所做的修改（無論是否已儲存）以及為它加入的音效都將被捨棄。", "このアイテムへの変更は、保存済みかどうかに関係なく破棄され、追加したサウンドも削除されます。", "이 항목에 대한 변경 사항(저장 여부와 관계없이)과 추가한 사운드가 모두 버려집니다.",
        "Se descartan tus cambios en este elemento, guardados o no, y también los sonidos que le añadiste.", "Ваши изменения этого предмета будут отменены, сохранённые или нет, как и добавленные вами звуки.", "Suas alterações neste item são descartadas, salvas ou não, assim como os sons que você adicionou.", "Οι αλλαγές σας σε αυτό το στοιχείο απορρίπτονται, αποθηκευμένες ή μη, όπως και οι ήχοι που προσθέσατε.",
        "Deine Änderungen an diesem Gegenstand werden verworfen, gespeichert oder nicht, ebenso die hinzugefügten Sounds.", "Vos modifications de cet objet sont annulées, enregistrées ou non, ainsi que les sons ajoutés.", "Vos modifications de cet objet sont annulées, enregistrées ou non, ainsi que les sons ajoutés.", "Twoje zmiany tego przedmiotu zostaną odrzucone, zapisane i niezapisane, podobnie jak dodane dźwięki.", "Ваші зміни цього предмета буде відкинуто, збережені чи ні, як і додані вами звуки.";
    cannot_be_undone: "This can't be undone.", "此操作无法撤销。", "此操作無法復原。", "この操作は元に戻せません。", "이 작업은 되돌릴 수 없습니다.",
        "Esto no se puede deshacer.", "Это действие нельзя отменить.", "Isso não pode ser desfeito.", "Η ενέργεια δεν αναιρείται.",
        "Das kann nicht rückgängig gemacht werden.", "Cette action est irréversible.", "Cette action est irréversible.", "Tej operacji nie można cofnąć.", "Цю дію не можна скасувати.";
    edited_by_you: "edited by you", "已由你修改", "已由你修改", "編集済み", "직접 편집함",
        "editado por ti", "изменено вами", "editado por você", "το επεξεργαστήκατε",
        "von dir bearbeitet", "modifié par vous", "modifié par vous", "zmienione przez ciebie", "змінено вами";
    name_hint: "Name shown in the hangar", "机库中显示的名称", "機庫中顯示的名稱", "格納庫に表示される名前", "격납고에 표시되는 이름",
        "Nombre que se muestra en el hangar", "Название, показываемое в ангаре", "Nome exibido no hangar", "Όνομα που εμφανίζεται στο υπόστεγο",
        "Name, der im Hangar angezeigt wird", "Nom affiché dans le hangar", "Nom affiché dans le hangar", "Nazwa pokazywana w hangarze", "Назва, що показується в ангарі";
    about_hint: "One line for the hangar", "机库中显示的一行说明", "機庫中顯示的一行說明", "格納庫に表示される一行の説明", "격납고에 표시되는 한 줄 설명",
        "Una línea para el hangar", "Одна строка для ангара", "Uma linha para o hangar", "Μία γραμμή για το υπόστεγο",
        "Eine Zeile für den Hangar", "Une ligne pour le hangar", "Une ligne pour le hangar", "Jedna linijka do hangaru", "Один рядок для ангара";
    author: "Author", "作者", "作者", "作者", "제작자",
        "Autor", "Автор", "Autor", "Δημιουργός",
        "Autor", "Auteur", "Auteur", "Autor", "Автор";
    author_hint: "Who made the mod", "模组作者", "模組作者", "このMODの作者", "모드를 만든 사람",
        "Quién hizo el mod", "Кто сделал мод", "Quem fez o mod", "Ποιος έφτιαξε το mod",
        "Wer den Mod gemacht hat", "Qui a créé le mod", "Qui a créé le mod", "Kto zrobił moda", "Хто зробив мод";
    author_hover: "For the whole mod. Saved into its mod.json.", "适用于整个模组，保存在其 mod.json 中。", "適用於整個模組，儲存在其 mod.json 中。", "MOD全体の設定です。mod.json に保存されます。", "모드 전체에 적용됩니다. mod.json에 저장됩니다.",
        "Para todo el mod. Se guarda en su mod.json.", "Для всего мода. Сохраняется в его mod.json.", "Para o mod inteiro. Salvo no mod.json dele.", "Για όλο το mod. Αποθηκεύεται στο mod.json του.",
        "Für den ganzen Mod. Wird in seiner mod.json gespeichert.", "Pour tout le mod. Enregistré dans son mod.json.", "Pour tout le mod. Enregistré dans son mod.json.", "Dla całego moda. Zapisywane w jego mod.json.", "Для всього мода. Зберігається в його mod.json.";
    needs: "Needs", "依赖", "相依模組", "必要なMOD", "필요한 모드",
        "Requiere", "Требует", "Requer", "Απαιτεί",
        "Benötigt", "Nécessite", "Nécessite", "Wymaga", "Потребує";
    needs_hover: "The mods this one needs, for the whole mod. Saved into its mod.json.", "本模组需要的模组，适用于整个模组，保存在其 mod.json 中。", "本模組需要的模組，適用於整個模組，儲存在其 mod.json 中。", "このMODに必要なMODです。MOD全体の設定で、mod.json に保存されます。", "이 모드에 필요한 모드입니다. 모드 전체에 적용되며 mod.json에 저장됩니다.",
        "Los mods que este necesita, para el mod entero. Se guarda en su mod.json.", "Моды, нужные этому, для всего мода. Сохраняется в его mod.json.", "Os mods de que este precisa, para o mod inteiro. Salvo no mod.json dele.", "Τα mod που χρειάζεται αυτό, για ολόκληρο το mod. Αποθηκεύεται στο mod.json του.",
        "Die Mods, die dieser braucht, für den ganzen Mod. Gespeichert in seiner mod.json.", "Les mods dont celui-ci a besoin, pour tout le mod. Enregistré dans son mod.json.", "Les mods dont celui-ci a besoin, pour tout le mod. Enregistré dans son mod.json.", "Mody wymagane przez ten, dla całego moda. Zapisywane w jego mod.json.", "Моди, потрібні цьому, для всього мода. Зберігається в його mod.json.";
    not_installed: "not installed", "未安装", "未安裝", "未インストール", "설치되지 않음",
        "no instalado", "не установлен", "não instalado", "δεν είναι εγκατεστημένο",
        "nicht installiert", "non installé", "non installé", "niezainstalowany", "не встановлено";
    no_other_mods: "No other mods to add.", "没有可添加的其他模组。", "沒有可加入的其他模組。", "追加できるMODはありません。", "추가할 다른 모드가 없습니다.",
        "No hay otros mods que añadir.", "Других модов для добавления нет.", "Não há outros mods para adicionar.", "Δεν υπάρχουν άλλα mod για προσθήκη.",
        "Keine weiteren Mods zum Hinzufügen.", "Aucun autre mod à ajouter.", "Aucun autre mod à ajouter.", "Brak innych modów do dodania.", "Інших модів для додавання немає.";
    needs_loop: "Two mods that need each other, directly or through others, never load.", "直接或间接互相依赖的两个模组都无法加载。", "直接或間接互相相依的兩個模組都無法載入。", "直接または他のMODを介して互いを必要とするMODは、どちらも読み込まれません。", "직접 또는 다른 모드를 거쳐 서로를 필요로 하는 두 모드는 모두 불러오지 못합니다.",
        "Dos mods que se necesitan mutuamente, directa o indirectamente, nunca se cargan.", "Два мода, нуждающиеся друг в друге напрямую или через другие, никогда не загрузятся.", "Dois mods que precisam um do outro, direta ou indiretamente, nunca carregam.", "Δύο mod που χρειάζονται το ένα το άλλο, άμεσα ή μέσω άλλων, δεν φορτώνουν ποτέ.",
        "Zwei Mods, die sich direkt oder über andere gegenseitig brauchen, werden nie geladen.", "Deux mods qui ont besoin l'un de l'autre, directement ou non, ne se chargent jamais.", "Deux mods qui ont besoin l'un de l'autre, directement ou non, ne se chargent jamais.", "Dwa mody wymagające się nawzajem, bezpośrednio lub przez inne, nigdy się nie wczytają.", "Два моди, що потребують один одного напряму чи через інші, ніколи не завантажаться.";
    rounds_a_minute: "ROUNDS A MINUTE", "每分钟射速", "每分鐘射速", "毎分発射数", "분당 발사 수",
        "DISPAROS POR MINUTO", "ВЫСТРЕЛОВ В МИНУТУ", "TIROS POR MINUTO", "ΒΟΛΕΣ ΑΝΑ ΛΕΠΤΟ",
        "SCHUSS PRO MINUTE", "COUPS PAR MINUTE", "COUPS PAR MINUTE", "STRZAŁY NA MINUTĘ", "ПОСТРІЛІВ ЗА ХВИЛИНУ";
    damage_per_shot: "DAMAGE PER SHOT", "单发伤害", "單發傷害", "1発のダメージ", "발당 피해량",
        "DAÑO POR DISPARO", "УРОН ЗА ВЫСТРЕЛ", "DANO POR TIRO", "ΖΗΜΙΑ ΑΝΑ ΒΟΛΗ",
        "SCHADEN PRO SCHUSS", "DÉGÂTS PAR TIR", "DÉGÂTS PAR TIR", "OBRAŻENIA / STRZAŁ", "ШКОДА ЗА ПОСТРІЛ";
    damage_per_second: "DAMAGE PER SECOND", "每秒伤害", "每秒傷害", "毎秒ダメージ", "초당 피해량",
        "DAÑO POR SEGUNDO", "УРОН В СЕКУНДУ", "DANO POR SEGUNDO", "ΖΗΜΙΑ ΑΝΑ ΔΕΥΤ.",
        "SCHADEN PRO SEKUNDE", "DÉGÂTS PAR SECONDE", "DÉGÂTS PAR SECONDE", "OBRAŻENIA / SEK.", "ШКОДА ЗА СЕКУНДУ";
    balance_score: "BALANCE SCORE", "平衡评分", "平衡評分", "バランス評価", "밸런스 점수",
        "EQUILIBRIO", "ОЦЕНКА БАЛАНСА", "EQUILÍBRIO", "ΒΑΘΜΟΣ ΙΣΟΡΡΟΠΙΑΣ",
        "BALANCEWERTUNG", "ÉQUILIBRAGE", "ÉQUILIBRAGE", "OCENA BALANSU", "ОЦІНКА БАЛАНСУ";
    band_weak: "Weak", "偏弱", "偏弱", "弱い", "약함",
        "Débil", "Слабое", "Fraco", "Αδύναμο",
        "Schwach", "Faible", "Faible", "Słaba", "Слабка";
    band_stock: "Stock-like", "接近原版", "接近原版", "標準並み", "기본에 가까움",
        "Como el original", "Как в игре", "Como o original", "Όπως του παιχνιδιού",
        "Wie im Spiel", "Comme l'origine", "Comme l'origine", "Jak w grze", "Як у грі";
    band_strong: "Strong", "偏强", "偏強", "強い", "강함",
        "Fuerte", "Сильное", "Forte", "Ισχυρό",
        "Stark", "Fort", "Fort", "Silna", "Сильна";
    band_very_strong: "Very strong", "很强", "很強", "とても強い", "매우 강함",
        "Muy fuerte", "Очень сильное", "Muito forte", "Πολύ ισχυρό",
        "Sehr stark", "Très fort", "Très fort", "Bardzo silna", "Дуже сильна";
    band_overpowered: "Overpowered", "过强", "過強", "強すぎる", "지나치게 강함",
        "Excesivo", "Чрезмерно сильное", "Apelão", "Υπερβολικά ισχυρό",
        "Übermächtig", "Surpuissant", "Surpuissant", "Przesadzona", "Надмірно сильна";
    score_help: "0 to 10. The game's own gun or shield of the same kind is 5. This is the manager's estimate, not a game number.", "0 到 10 分。游戏自带的同类枪或盾为 5 分。这是管理器的估算，并非游戏数值。", "0 到 10 分。遊戲內建的同類槍或盾為 5 分。這是管理器的估算，並非遊戲數值。", "0〜10。ゲーム標準の同じ種類の銃や盾が5です。マネージャーによる目安で、ゲームの数値ではありません。", "0에서 10까지. 같은 종류의 게임 기본 총기나 방패는 5입니다. 이는 매니저의 추정치이며 게임 수치가 아닙니다.",
        "De 0 a 10. El arma o escudo propio del juego del mismo tipo es un 5. Es una estimación del gestor, no un número del juego.", "От 0 до 10. Стандартное оружие или щит игры того же типа — это 5. Это оценка менеджера, а не число из игры.", "De 0 a 10. A arma ou o escudo do próprio jogo do mesmo tipo vale 5. É uma estimativa do gerenciador, não um número do jogo.", "Από 0 έως 10. Το όπλο ή η ασπίδα του ίδιου τύπου από το παιχνίδι είναι 5. Είναι εκτίμηση του διαχειριστή, όχι τιμή του παιχνιδιού.",
        "0 bis 10. Die spieleigene Waffe oder der Schild derselben Art ist eine 5. Das ist die Schätzung des Managers, keine Zahl des Spiels.", "De 0 à 10. L'arme ou le bouclier du jeu de même type vaut 5. C'est une estimation du gestionnaire, pas une valeur du jeu.", "De 0 à 10. L'arme ou le bouclier du jeu de même type vaut 5. C'est une estimation du gestionnaire, pas une valeur du jeu.", "Od 0 do 10. Broń lub tarcza z gry tego samego rodzaju to 5. To ocena menedżera, nie liczba z gry.", "Від 0 до 10. Зброя чи щит гри того самого типу — це 5. Це оцінка менеджера, а не число з гри.";
    lock_card: "LOCK-ON", "锁定", "鎖定", "ロックオン", "록온",
        "FIJADO DE BLANCO", "ЗАХВАТ ЦЕЛИ", "TRAVA DE MIRA", "ΚΛΕΙΔΩΜΑ",
        "ZIELERFASSUNG", "VERROUILLAGE", "VERROUILLAGE", "NAMIERZANIE", "ЗАХОПЛЕННЯ ЦІЛІ";
    lock_time: "Lock time", "锁定时间", "鎖定時間", "ロック時間", "록온 시간",
        "Tiempo de fijado", "Время захвата", "Tempo de trava", "Χρόνος κλειδώματος",
        "Erfassungszeit", "Temps de verrouillage", "Temps de verrouillage", "Czas namierzania", "Час захоплення";
    lock_time_help: "Seconds for each lock.", "每次锁定所需的秒数。", "每次鎖定所需的秒數。", "1ロックにかかる秒数です。", "록온 한 번에 걸리는 시간(초)입니다.",
        "Segundos por cada fijado.", "Секунды на каждый захват.", "Segundos para cada trava.", "Δευτερόλεπτα για κάθε κλείδωμα.",
        "Sekunden je Erfassung.", "Secondes par verrouillage.", "Secondes par verrouillage.", "Sekundy na każde namierzenie.", "Секунди на кожне захоплення.";
    lock_range: "Lock range", "锁定距离", "鎖定距離", "ロック距離", "록온 거리",
        "Alcance de fijado", "Дальность захвата", "Alcance da trava", "Εμβέλεια κλειδώματος",
        "Erfassungsreichweite", "Portée de verrouillage", "Portée de verrouillage", "Zasięg namierzania", "Дальність захоплення";
    lock_range_help: "How far the seeker looks for targets and holds its locks, in metres.", "搜索目标和保持锁定的距离（米）。", "搜尋目標與保持鎖定的距離（公尺）。", "目標を探してロックを保つ距離（メートル）です。", "목표를 찾고 록온을 유지하는 거리(미터)입니다.",
        "Hasta dónde busca objetivos y mantiene fijados el buscador, en metros.", "Как далеко головка ищет цели и держит захват, в метрах.", "Até onde o buscador procura alvos e mantém as travas, em metros.", "Πόσο μακριά ψάχνει ο ανιχνευτής στόχους και κρατά τα κλειδώματα, σε μέτρα.",
        "Wie weit der Suchkopf Ziele sucht und erfasst hält, in Metern.", "Distance à laquelle l'autodirecteur cherche et garde ses cibles, en mètres.", "Distance à laquelle l'autodirecteur cherche et garde ses cibles, en mètres.", "Jak daleko głowica szuka celów i utrzymuje namierzenie, w metrach.", "Як далеко головка шукає цілі та тримає захоплення, у метрах.";
    lock_cone: "Lock cone", "锁定角度", "鎖定角度", "ロック角度", "록온 각도",
        "Cono de fijado", "Конус захвата", "Cone de trava", "Κώνος κλειδώματος",
        "Erfassungskegel", "Cône de verrouillage", "Cône de verrouillage", "Stożek namierzania", "Конус захоплення";
    lock_cone_help: "Degrees off the reticle the seeker looks. The HUD's dashed circle is this wide.", "导引头从准星向外搜索的角度。HUD 虚线圆的大小与之一致。", "尋標器從準星向外搜尋的角度。HUD 虛線圓的大小與之一致。", "照準からシーカーが探す角度です。HUD の破線の円はこの広さになります。", "조준점에서 시커가 탐색하는 각도입니다. HUD의 점선 원이 이 크기입니다.",
        "Grados desde la retícula en que busca el buscador. El círculo discontinuo del HUD tiene ese ancho.", "Угол поиска от прицельной марки в градусах. Такова ширина пунктирного круга на HUD.", "Graus a partir da mira em que o buscador procura. O círculo tracejado do HUD tem essa largura.", "Μοίρες από το στόχαστρο όπου ψάχνει ο ανιχνευτής. Ο διακεκομμένος κύκλος του HUD έχει αυτό το πλάτος.",
        "Grad abseits des Fadenkreuzes, in denen gesucht wird. So weit ist der gestrichelte Kreis im HUD.", "Degrés autour du réticule explorés par l'autodirecteur. Le cercle en pointillés du HUD a cette largeur.", "Degrés autour du réticule explorés par l'autodirecteur. Le cercle en pointillés du HUD a cette largeur.", "O ile stopni od celownika szuka głowica. Tak szeroki jest przerywany okrąg na HUD.", "Кут пошуку від прицільної марки в градусах. Такої ширини пунктирне коло на HUD.";
    max_locks: "Most locks", "最多锁定数", "最多鎖定數", "最大ロック数", "최대 록온 수",
        "Máximo de fijados", "Максимум захватов", "Máximo de travas", "Μέγιστα κλειδώματα",
        "Max. Erfassungen", "Verrouillages max.", "Verrouillages max.", "Maks. namierzeń", "Макс. захоплень";
    max_locks_help: "The most locks at once.", "同时锁定的最大数量。", "同時鎖定的最大數量。", "同時にロックできる最大数です。", "동시에 록온할 수 있는 최대 수입니다.",
        "Fijados simultáneos como máximo.", "Наибольшее число захватов одновременно.", "O máximo de travas ao mesmo tempo.", "Τα περισσότερα κλειδώματα ταυτόχρονα.",
        "Die meisten Erfassungen gleichzeitig.", "Le nombre maximal de verrouillages simultanés.", "Le nombre maximal de verrouillages simultanés.", "Najwięcej namierzeń naraz.", "Найбільша кількість захоплень одночасно.";
    max_locks_gun: "0 means the rounds loaded.", "0 表示按装填的弹数。", "0 表示按裝填的彈數。", "0 は装填している弾数です。", "0은 장전된 탄 수를 뜻합니다.",
        "0 significa los proyectiles cargados.", "0 — по числу заряженных ракет.", "0 significa os projéteis carregados.", "Το 0 σημαίνει όσα βλήματα είναι γεμισμένα.",
        "0 bedeutet die geladenen Geschosse.", "0 signifie les projectiles chargés.", "0 signifie les projectiles chargés.", "0 oznacza liczbę załadowanych pocisków.", "0 — за кількістю заряджених ракет.";
    max_locks_rack: "0 means the salvo.", "0 表示按齐射数。", "0 表示按齊射數。", "0 は一斉射の数です。", "0은 일제 사격 수를 뜻합니다.",
        "0 significa la salva.", "0 — по размеру залпа.", "0 significa a salva.", "Το 0 σημαίνει την ομοβροντία.",
        "0 bedeutet die Salve.", "0 signifie la salve.", "0 signifie la salve.", "0 oznacza salwę.", "0 — за розміром залпу.";
    locks_per_target: "Per target", "单目标锁定", "單目標鎖定", "目標ごと", "목표당",
        "Por objetivo", "На цель", "Por alvo", "Ανά στόχο",
        "Pro Ziel", "Par cible", "Par cible", "Na cel", "На ціль";
    locks_per_target_help: "The most locks on one target, when there are fewer targets than locks.", "目标少于锁定数时，单个目标的最大锁定数。", "目標少於鎖定數時，單一目標的最大鎖定數。", "目標がロック数より少ないとき、1つの目標に重ねる最大数です。", "목표가 록온 수보다 적을 때 한 목표에 겹치는 최대 수입니다.",
        "Máximo de fijados en un objetivo cuando hay menos objetivos que fijados.", "Наибольшее число захватов на одной цели, когда целей меньше, чем захватов.", "O máximo de travas num alvo, quando há menos alvos que travas.", "Τα περισσότερα κλειδώματα σε έναν στόχο, όταν οι στόχοι είναι λιγότεροι από τα κλειδώματα.",
        "Meiste Erfassungen auf einem Ziel, wenn es weniger Ziele als Erfassungen gibt.", "Le maximum de verrouillages sur une cible quand il y a moins de cibles que de verrouillages.", "Le maximum de verrouillages sur une cible quand il y a moins de cibles que de verrouillages.", "Najwięcej namierzeń na jednym celu, gdy celów jest mniej niż namierzeń.", "Найбільше захоплень на одній цілі, коли цілей менше, ніж захоплень.";
    lock_drop: "Drop time", "脱锁时间", "脫鎖時間", "ロック解除時間", "록온 해제 시간",
        "Tiempo de pérdida", "Время потери", "Tempo de perda", "Χρόνος απώλειας",
        "Verlustzeit", "Temps de perte", "Temps de perte", "Czas utraty", "Час втрати";
    lock_drop_help: "Seconds a locked target may stay out of the circle or the range before its lock drops.", "已锁定目标离开圆圈或超出距离后，经过多少秒解除锁定。", "已鎖定目標離開圓圈或超出距離後，經過多少秒解除鎖定。", "ロックした目標が円や距離の外に出てから、ロックが外れるまでの秒数です。", "록온한 목표가 원이나 거리를 벗어난 뒤 록온이 풀리기까지의 시간(초)입니다.",
        "Segundos que un objetivo fijado puede salir del círculo o del alcance antes de perder el fijado.", "Сколько секунд захваченная цель может быть вне круга или дальности, прежде чем захват сорвётся.", "Segundos que um alvo travado pode ficar fora do círculo ou do alcance antes de perder a trava.", "Δευτερόλεπτα που ένας κλειδωμένος στόχος μπορεί να μείνει εκτός κύκλου ή εμβέλειας πριν χαθεί το κλείδωμα.",
        "Sekunden, die ein erfasstes Ziel außerhalb von Kreis oder Reichweite bleiben darf.", "Secondes qu'une cible verrouillée peut passer hors du cercle ou de la portée avant perte.", "Secondes qu'une cible verrouillée peut passer hors du cercle ou de la portée avant perte.", "Ile sekund namierzony cel może być poza okręgiem lub zasięgiem, zanim namierzenie przepadnie.", "Скільки секунд захоплена ціль може бути поза колом чи дальністю, перш ніж захоплення зірветься.";
    lock_tones: "Tones", "提示音", "提示音", "ロック音", "록온 신호음",
        "Tonos", "Сигналы", "Tons", "Ήχοι",
        "Töne", "Tonalités", "Tonalités", "Sygnały", "Сигнали";
    lock_tones_help: "A short tone each lock and a steady tone at full lock.", "每次锁定发出短音，全部锁定后发出长音。", "每次鎖定發出短音，全部鎖定後發出長音。", "ロックするたびに短い音、すべてロックすると連続音が鳴ります。", "록온할 때마다 짧은 음, 모두 록온하면 연속음이 납니다.",
        "Un tono corto en cada fijado y uno continuo al completarlos.", "Короткий сигнал на каждый захват и непрерывный при полном захвате.", "Um tom curto a cada trava e um tom contínuo com todas.", "Ένας σύντομος ήχος σε κάθε κλείδωμα και ένας συνεχής στο πλήρες κλείδωμα.",
        "Ein kurzer Ton je Erfassung und ein Dauerton bei voller Erfassung.", "Un bip à chaque verrouillage et une tonalité continue au verrouillage complet.", "Un bip à chaque verrouillage et une tonalité continue au verrouillage complet.", "Krótki sygnał przy każdym namierzeniu i ciągły przy pełnym.", "Короткий сигнал на кожне захоплення й безперервний при повному.";
    target_order: "Target order", "目标顺序", "目標順序", "目標の順序", "목표 순서",
        "Orden de objetivos", "Порядок целей", "Ordem dos alvos", "Σειρά στόχων",
        "Zielreihenfolge", "Ordre des cibles", "Ordre des cibles", "Kolejność celów", "Порядок цілей";
    target_order_help: "Which classes lock first. The nearest goes first within a class.", "优先锁定的种类。同一种类中先锁定最近的。", "優先鎖定的種類。同一種類中先鎖定最近的。", "先にロックする種類の順です。同じ種類では近いものが先です。", "먼저 록온할 종류의 순서입니다. 같은 종류에서는 가까운 것이 먼저입니다.",
        "Qué clases se fijan primero. Dentro de una clase va primero el más cercano.", "Какие классы захватываются первыми. Внутри класса — сначала ближайший.", "Quais classes travam primeiro. Dentro da classe, o mais próximo vai antes.", "Ποιες κλάσεις κλειδώνονται πρώτες. Μέσα σε μια κλάση προηγείται ο πλησιέστερος.",
        "Welche Klassen zuerst erfasst werden. Innerhalb einer Klasse das nächste zuerst.", "Les classes verrouillées en premier. Dans une classe, la plus proche d'abord.", "Les classes verrouillées en premier. Dans une classe, la plus proche d'abord.", "Które klasy są namierzane najpierw. W obrębie klasy najpierw najbliższy.", "Які класи захоплюються першими. Усередині класу — спершу найближчий.";
    class_tsf: "Rival TSF", "敌方战术机", "敵方戰術機", "対戦相手の戦術機", "상대 전술기",
        "TSF rival", "Вражеский TSF", "TSF rival", "Αντίπαλο TSF",
        "Gegnerischer TSF", "TSF rival", "TSF rival", "Wrogi TSF", "Ворожий TSF";
    class_destroyer: "Destroyer-class", "突击级", "突擊級", "突撃級", "돌격급",
        "Clase Destroyer", "Класс Destroyer", "Classe Destroyer", "Κλάση Destroyer",
        "Destroyer-Klasse", "Classe Destroyer", "Classe Destroyer", "Klasa Destroyer", "Клас Destroyer";
    class_grappler: "Grappler-class", "要击级", "要擊級", "要撃級", "요격급",
        "Clase Grappler", "Класс Grappler", "Classe Grappler", "Κλάση Grappler",
        "Grappler-Klasse", "Classe Grappler", "Classe Grappler", "Klasa Grappler", "Клас Grappler";
    class_laser: "Laser-class", "光线级", "光線級", "光線級", "광선급",
        "Clase Laser", "Класс Laser", "Classe Laser", "Κλάση Laser",
        "Laser-Klasse", "Classe Laser", "Classe Laser", "Klasa Laser", "Клас Laser";
    class_tank: "Tank-class", "战车级", "戰車級", "戦車級", "전차급",
        "Clase Tank", "Класс Tank", "Classe Tank", "Κλάση Tank",
        "Tank-Klasse", "Classe Tank", "Classe Tank", "Klasa Tank", "Клас Tank";
    class_soldier: "Soldier-class", "士兵级", "士兵級", "兵士級", "병사급",
        "Clase Soldier", "Класс Soldier", "Classe Soldier", "Κλάση Soldier",
        "Soldier-Klasse", "Classe Soldier", "Classe Soldier", "Klasa Soldier", "Клас Soldier";
    move_up: "Move up", "上移", "上移", "上へ移動", "위로 이동",
        "Subir", "Выше", "Mover para cima", "Μετακίνηση πάνω",
        "Nach oben", "Monter", "Monter", "W górę", "Вище";
    move_down: "Move down", "下移", "下移", "下へ移動", "아래로 이동",
        "Bajar", "Ниже", "Mover para baixo", "Μετακίνηση κάτω",
        "Nach unten", "Descendre", "Descendre", "W dół", "Нижче";
    projectile_card: "PROJECTILE", "弹体", "彈體", "弾体", "발사체",
        "PROYECTIL", "СНАРЯД", "PROJÉTIL", "ΒΛΗΜΑ",
        "PROJEKTIL", "PROJECTILE", "PROJECTILE", "POCISK", "СНАРЯД";
    projectile_kind: "Kind", "类型", "類型", "種類", "종류",
        "Tipo", "Тип", "Tipo", "Είδος",
        "Art", "Type", "Type", "Rodzaj", "Тип";
    projectile_kind_help: "What the gun fires.", "这把枪发射什么。", "這把槍發射什麼。", "この銃が撃つものです。", "이 총이 발사하는 것입니다.",
        "Lo que dispara el arma.", "Чем стреляет оружие.", "O que a arma dispara.", "Αυτό που εκτοξεύει το όπλο.",
        "Was die Waffe verschießt.", "Ce que tire l'arme.", "Ce que tire l'arme.", "Czym strzela broń.", "Чим стріляє зброя.";
    kind_round: "Round", "实弹", "實彈", "実弾", "탄환",
        "Proyectil", "Снаряд", "Projétil", "Βλήμα",
        "Geschoss", "Obus", "Obus", "Pocisk", "Снаряд";
    kind_explosive: "Explosive", "爆炸弹", "爆炸彈", "炸裂弾", "폭발탄",
        "Explosivo", "Фугас", "Explosivo", "Εκρηκτικό",
        "Sprenggeschoss", "Explosif", "Explosif", "Wybuchowy", "Фугас";
    kind_beam: "Beam", "光束", "光束", "ビーム", "빔",
        "Rayo", "Луч", "Feixe", "Δέσμη",
        "Strahl", "Rayon", "Rayon", "Wiązka", "Промінь";
    kind_missile: "Missile", "导弹", "飛彈", "ミサイル", "미사일",
        "Misil", "Ракета", "Míssil", "Πύραυλος",
        "Rakete", "Missile", "Missile", "Rakieta", "Ракета";
    link_speed_taken: "Taken from Round speed under Firepower.", "取自“火力”中的弹速。", "取自「火力」中的彈速。", "「火力」の弾速を使っています。", "'화력'의 탄속을 사용합니다.",
        "Tomada de la velocidad en Potencia de fuego.", "Берётся из скорости в разделе «Огневая мощь».", "Vem da velocidade em Poder de fogo.", "Από την ταχύτητα στην Ισχύ πυρός.",
        "Übernommen von der Geschwindigkeit unter Feuerkraft.", "Reprise de la vitesse sous Puissance de feu.", "Reprise de la vitesse sous Puissance de feu.", "Pobrana z prędkości w sekcji Siła ognia.", "Береться зі швидкості в розділі «Вогнева міць».";
    ai_wing_note: "AI wingmen always fire the game's plain round.", "AI 僚机始终发射游戏的普通子弹。", "AI 僚機一律發射遊戲的普通子彈。", "AI僚機は常にゲームの通常弾を撃ちます。", "AI 윙맨은 항상 게임의 일반 탄환을 발사합니다.",
        "Los compañeros de IA siempre disparan el proyectil normal del juego.", "Ведомые под управлением ИИ всегда стреляют обычным снарядом игры.", "Os alas da IA sempre disparam o projétil padrão do jogo.", "Οι συμπτεριτές της AI ρίχνουν πάντα το απλό βλήμα του παιχνιδιού.",
        "KI-Flügelmänner feuern immer das normale Geschoss des Spiels.", "Les ailiers IA tirent toujours le projectile standard du jeu.", "Les ailiers IA tirent toujours le projectile standard du jeu.", "Skrzydłowi SI zawsze strzelają zwykłym pociskiem z gry.", "Ведені під керуванням ШІ завжди стріляють звичайним снарядом гри.";
    shot_speed: "Speed", "速度", "速度", "速度", "속도",
        "Velocidad", "Скорость", "Velocidade", "Ταχύτητα",
        "Tempo", "Vitesse", "Vitesse", "Prędkość", "Швидкість";
    shot_speed_help: "Metres a second; for a missile, its top speed. Left alone, a round or shell takes the gun's round speed.", "米/秒；导弹为最高速度。不设置时，子弹和炮弹使用枪的弹速。", "公尺/秒；飛彈為最高速度。不設定時，子彈和砲彈使用槍的彈速。", "メートル毎秒。ミサイルは最高速度です。未設定の弾と榴弾は銃の弾速を使います。", "초당 미터. 미사일은 최고 속도입니다. 설정하지 않으면 탄환과 포탄은 총의 탄속을 사용합니다.",
        "Metros por segundo; para un misil, su velocidad máxima. Sin tocar, un proyectil toma la velocidad del arma.", "Метры в секунду; для ракеты — максимальная скорость. Без изменения снаряд берёт скорость оружия.", "Metros por segundo; para um míssil, a velocidade máxima. Sem mexer, o projétil usa a velocidade da arma.", "Μέτρα το δευτερόλεπτο· για πύραυλο, η μέγιστη ταχύτητα. Αν δεν αλλάξει, το βλήμα παίρνει την ταχύτητα του όπλου.",
        "Meter pro Sekunde; bei Raketen die Höchstgeschwindigkeit. Unverändert gilt die Geschossgeschwindigkeit der Waffe.", "Mètres par seconde ; pour un missile, sa vitesse maximale. Non modifié, l'obus prend celle de l'arme.", "Mètres par seconde ; pour un missile, sa vitesse maximale. Non modifié, l'obus prend celle de l'arme.", "Metry na sekundę; dla rakiety prędkość maksymalna. Bez zmian pocisk bierze prędkość broni.", "Метри за секунду; для ракети — максимальна швидкість. Без змін снаряд бере швидкість зброї.";
    shot_gravity: "Gravity", "重力", "重力", "重力", "중력",
        "Gravedad", "Гравитация", "Gravidade", "Βαρύτητα",
        "Schwerkraft", "Gravité", "Gravité", "Grawitacja", "Гравітація";
    shot_gravity_help: "How much it falls, against the game's rounds. 0 flies straight.", "相对游戏子弹的下坠量。0 为直线飞行。", "相對遊戲子彈的下墜量。0 為直線飛行。", "ゲームの弾に対する落下の倍率です。0なら直進します。", "게임 탄환 대비 낙하량입니다. 0이면 직진합니다.",
        "Cuánto cae, frente a los proyectiles del juego. 0 vuela recto.", "Насколько сильно падает по сравнению со снарядами игры. 0 — летит прямо.", "Quanto cai, em relação aos projéteis do jogo. 0 voa reto.", "Πόσο πέφτει σε σχέση με τα βλήματα του παιχνιδιού. Με 0 πετά ευθεία.",
        "Wie stark es fällt, verglichen mit den Spielgeschossen. 0 fliegt gerade.", "Sa chute par rapport aux obus du jeu. 0 vole droit.", "Sa chute par rapport aux obus du jeu. 0 vole droit.", "Jak mocno opada względem pocisków z gry. 0 leci prosto.", "Наскільки падає порівняно зі снарядами гри. 0 — летить прямо.";
    shot_pierce: "Pierce", "贯穿", "貫穿", "貫通", "관통",
        "Perforación", "Пробитие", "Perfuração", "Διάτρηση",
        "Durchschlag", "Perforation", "Perforation", "Przebicie", "Пробиття";
    shot_pierce_help: "How many BETA it goes on through.", "可继续贯穿的 BETA 数量。", "可繼續貫穿的 BETA 數量。", "貫通して進むBETAの数です。", "관통하고 지나가는 BETA의 수입니다.",
        "A cuántos BETA más atraviesa.", "Скольких ещё БЕТА прошивает.", "Quantos BETA ele ainda atravessa.", "Πόσους BETA συνεχίζει και διαπερνά.",
        "Wie viele BETA es weiter durchschlägt.", "Combien de BETA il traverse ensuite.", "Combien de BETA il traverse ensuite.", "Przez ile kolejnych BETA przechodzi.", "Крізь скількох іще BETA проходить.";
    burst_radius: "Burst radius", "爆炸半径", "爆炸半徑", "爆発半径", "폭발 반경",
        "Radio de explosión", "Радиус взрыва", "Raio da explosão", "Ακτίνα έκρηξης",
        "Explosionsradius", "Rayon d'explosion", "Rayon d'explosion", "Promień wybuchu", "Радіус вибуху";
    burst_radius_help: "Metres.", "单位为米。", "單位為公尺。", "単位はメートルです。", "단위는 미터입니다.",
        "Metros.", "Метры.", "Metros.", "Μέτρα.",
        "Meter.", "Mètres.", "Mètres.", "Metry.", "Метри.";
    burst_damage: "Burst damage", "爆炸伤害", "爆炸傷害", "爆発ダメージ", "폭발 피해량",
        "Daño de explosión", "Урон взрыва", "Dano da explosão", "Ζημιά έκρηξης",
        "Explosionsschaden", "Dégâts d'explosion", "Dégâts d'explosion", "Obrażenia wybuchu", "Шкода від вибуху";
    burst_damage_help: "Damage at the middle of the burst. A direct hit also does the gun's damage.", "爆炸中心的伤害。直接命中时还会造成枪的伤害。", "爆炸中心的傷害。直接命中時還會造成槍的傷害。", "爆発の中心でのダメージです。直撃すると銃のダメージも加わります。", "폭발 중심의 피해량입니다. 직격하면 총의 피해량도 더해집니다.",
        "Daño en el centro de la explosión. Un impacto directo hace además el daño del arma.", "Урон в центре взрыва. Прямое попадание наносит ещё и урон оружия.", "Dano no meio da explosão. Um acerto direto também causa o dano da arma.", "Ζημιά στο κέντρο της έκρηξης. Ένα άμεσο χτύπημα κάνει και τη ζημιά του όπλου.",
        "Schaden im Zentrum der Explosion. Ein Volltreffer verursacht zusätzlich den Waffenschaden.", "Dégâts au centre de l'explosion. Un coup direct inflige aussi les dégâts de l'arme.", "Dégâts au centre de l'explosion. Un coup direct inflige aussi les dégâts de l'arme.", "Obrażenia w środku wybuchu. Bezpośrednie trafienie zadaje też obrażenia broni.", "Шкода в центрі вибуху. Пряме влучання завдає ще й шкоди зброї.";
    burst_falloff: "Falloff", "伤害衰减", "傷害衰減", "威力減衰", "피해 감쇠",
        "Atenuación", "Спад урона", "Atenuação", "Εξασθένηση",
        "Abfall", "Atténuation", "Atténuation", "Spadek", "Спад";
    burst_falloff_help: "The share of the burst damage lost by its edge.", "爆炸边缘损失的伤害比例。", "爆炸邊緣損失的傷害比例。", "爆発の端で失われるダメージの割合です。", "폭발 가장자리에서 줄어드는 피해 비율입니다.",
        "La parte del daño de explosión que se pierde hacia su borde.", "Доля урона взрыва, теряемая к его краю.", "A parte do dano da explosão perdida até a borda.", "Το μερίδιο της ζημιάς έκρηξης που χάνεται ως την άκρη της.",
        "Anteil des Explosionsschadens, der bis zum Rand verloren geht.", "La part des dégâts d'explosion perdue vers le bord.", "La part des dégâts d'explosion perdue vers le bord.", "Część obrażeń wybuchu tracona ku jego krawędzi.", "Частка шкоди вибуху, що втрачається до його краю.";
    beam_range: "Range", "射程", "射程", "射程", "사거리",
        "Alcance", "Дальность", "Alcance", "Εμβέλεια",
        "Reichweite", "Portée", "Portée", "Zasięg", "Дальність";
    beam_range_help: "Metres the beam reaches.", "光束到达的距离（米）。", "光束到達的距離（公尺）。", "ビームが届く距離（メートル）です。", "빔이 닿는 거리(미터)입니다.",
        "Metros que alcanza el rayo.", "Дальность луча в метрах.", "Metros que o feixe alcança.", "Μέτρα που φτάνει η δέσμη.",
        "Meter, die der Strahl reicht.", "Portée du rayon en mètres.", "Portée du rayon en mètres.", "Ile metrów sięga wiązka.", "Скільки метрів сягає промінь.";
    beam_width: "Beam width", "光束宽度", "光束寬度", "ビームの幅", "빔 너비",
        "Ancho del rayo", "Ширина луча", "Largura do feixe", "Πλάτος δέσμης",
        "Strahlbreite", "Largeur du rayon", "Largeur du rayon", "Szerokość wiązki", "Ширина променя";
    beam_width_help: "Metres.", "单位为米。", "單位為公尺。", "単位はメートルです。", "단위는 미터입니다.",
        "Metros.", "Метры.", "Metros.", "Μέτρα.",
        "Meter.", "Mètres.", "Mètres.", "Metry.", "Метри.";
    missile_accel: "Acceleration", "加速度", "加速度", "加速度", "가속도",
        "Aceleración", "Ускорение", "Aceleração", "Επιτάχυνση",
        "Beschleunigung", "Accélération", "Accélération", "Przyspieszenie", "Прискорення";
    hangar_card: "HANGAR", "机库", "機庫", "格納庫", "격납고",
        "HANGAR", "АНГАР", "HANGAR", "ΥΠΟΣΤΕΓΟ",
        "HANGAR", "HANGAR", "HANGAR", "HANGAR", "АНГАР";
    hangar_tab: "Hangar tab", "机库分类", "機庫分類", "格納庫のタブ", "격납고 탭",
        "Pestaña del hangar", "Вкладка ангара", "Aba do hangar", "Καρτέλα υποστέγου",
        "Hangar-Tab", "Onglet du hangar", "Onglet du hangar", "Karta hangaru", "Вкладка ангара";
    hangar_tab_help: "The tab it goes under in the hangar's equipment picker.", "它在机库装备选择窗口中所在的分类页。", "它在機庫裝備選擇視窗中所在的分類頁。", "格納庫の装備選択でこれが入るタブです。", "격납고 장비 선택 창에서 들어가는 탭입니다.",
        "La pestaña bajo la que aparece en el selector de equipo del hangar.", "Вкладка в выборе снаряжения ангара, где будет предмет.", "A aba em que aparece no seletor de equipamento do hangar.", "Η καρτέλα όπου εμφανίζεται στον επιλογέα εξοπλισμού του υποστέγου.",
        "Der Tab, unter dem er in der Ausrüstungsauswahl des Hangars steht.", "L'onglet sous lequel il apparaît dans le choix d'équipement du hangar.", "L'onglet sous lequel il apparaît dans le choix d'équipement du hangar.", "Karta, pod którą trafia w wyborze wyposażenia w hangarze.", "Вкладка, під якою предмет з'являється у виборі спорядження в ангарі.";
    tab_one_handed: "One-handed", "单手", "單手", "片手持ち", "한 손",
        "A una mano", "Одноручное", "Uma mão", "Ενός χεριού",
        "Einhändig", "À une main", "À une main", "Jednoręczna", "Одноручна";
    tab_two_handed: "Two-handed", "双手", "雙手", "両手持ち", "양손",
        "A dos manos", "Двуручное", "Duas mãos", "Δύο χεριών",
        "Zweihändig", "À deux mains", "À deux mains", "Dwuręczna", "Дворучна";
    tab_blade: "Blade", "刀剑", "刀劍", "ブレード", "도검",
        "Hoja", "Клинок", "Lâmina", "Λεπίδα",
        "Klinge", "Lame", "Lame", "Ostrze", "Клинок";
    tab_shield: "Shield", "盾牌", "盾牌", "シールド", "방패",
        "Escudo", "Щит", "Escudo", "Ασπίδα",
        "Schild", "Bouclier", "Bouclier", "Tarcza", "Щит";
    tab_other: "Other", "其他", "其他", "その他", "기타",
        "Otro", "Другое", "Outro", "Άλλο",
        "Sonstiges", "Autre", "Autre", "Inne", "Інше";
    hangar_drag: "Drag", "阻力", "阻力", "空気抵抗", "공기 저항",
        "Resistencia", "Сопротивление", "Arrasto", "Οπισθέλκουσα",
        "Luftwiderstand", "Traînée", "Traînée", "Opór", "Опір";
    hangar_drag_help: "What carrying it adds to the machine's air drag: 0.04 is 4 % more.", "携带它给机体增加的空气阻力：0.04 表示增加 4%。", "攜帶它給機體增加的空氣阻力：0.04 表示增加 4%。", "装備すると機体の空気抵抗が増える量です。0.04 で 4% 増えます。", "장비하면 기체의 공기 저항이 늘어나는 양입니다. 0.04는 4% 증가입니다.",
        "Lo que llevarlo añade a la resistencia aerodinámica de la máquina: 0,04 es un 4 % más.", "Добавка к аэродинамическому сопротивлению машины при ношении: 0,04 — на 4 % больше.", "O que carregar isso soma ao arrasto da máquina: 0,04 é 4% a mais.", "Όσο προσθέτει η μεταφορά του στην αεροδυναμική αντίσταση του μηχανήματος: 0,04 είναι 4% παραπάνω.",
        "Zusätzlicher Luftwiderstand der Maschine beim Tragen: 0,04 sind 4 % mehr.", "Ce que son port ajoute à la traînée de la machine : 0,04 vaut 4 % de plus.", "Ce que son port ajoute à la traînée de la machine : 0,04 vaut 4 % de plus.", "O ile noszenie zwiększa opór powietrza maszyny: 0,04 to o 4% więcej.", "Скільки його носіння додає до опору повітря машини: 0,04 — це на 4 % більше.";
    unlocked_by: "Unlocked by", "解锁条件", "解鎖條件", "解禁条件", "해금 조건",
        "Se desbloquea con", "Открывается через", "Desbloqueado por", "Ξεκλειδώνεται από",
        "Freigeschaltet durch", "Débloqué par", "Débloqué par", "Odblokowywane przez", "Відкривається через";
    unlocked_by_help: "Research that must be done before the hangar offers it.", "完成这项研发后，机库才会提供它。", "完成這項研發後，機庫才會提供它。", "この研究が終わるまで格納庫には出ません。", "이 연구를 마쳐야 격납고에 나옵니다.",
        "Investigación necesaria antes de que el hangar lo ofrezca.", "Исследование, нужное, чтобы ангар это предложил.", "Pesquisa exigida antes de o hangar oferecer.", "Έρευνα που πρέπει να γίνει πριν το προσφέρει το υπόστεγο.",
        "Forschung, die nötig ist, bevor der Hangar es anbietet.", "Recherche à terminer avant que le hangar le propose.", "Recherche à terminer avant que le hangar le propose.", "Badania wymagane, zanim hangar to zaproponuje.", "Дослідження, потрібне, щоб ангар це запропонував.";
    unlock_nothing: "Nothing", "无", "無", "なし", "없음",
        "Nada", "Ничего", "Nada", "Τίποτα",
        "Nichts", "Rien", "Rien", "Nic", "Нічого";
    hangar_issued: "In the hangar", "机库中提供", "機庫中提供", "格納庫に表示", "격납고에 표시",
        "En el hangar", "В ангаре", "No hangar", "Στο υπόστεγο",
        "Im Hangar", "Dans le hangar", "Dans le hangar", "W hangarze", "В ангарі";
    hangar_issued_help: "Unticked, the hangar doesn't offer it.", "取消勾选后，机库不再提供它。", "取消勾選後，機庫不再提供它。", "チェックを外すと格納庫に出ません。", "체크를 해제하면 격납고에 나오지 않습니다.",
        "Sin marcar, el hangar no lo ofrece.", "Без отметки ангар его не предлагает.", "Desmarcado, o hangar não oferece.", "Αν δεν είναι επιλεγμένο, το υπόστεγο δεν το προσφέρει.",
        "Ohne Haken bietet der Hangar es nicht an.", "Décoché, le hangar ne le propose pas.", "Décoché, le hangar ne le propose pas.", "Po odznaczeniu hangar tego nie proponuje.", "Без позначки ангар цього не пропонує.";
    rack_card: "RACK", "挂架", "掛架", "ラック", "랙",
        "CONTENEDOR", "ПУСКОВАЯ", "LANÇADOR", "ΒΑΣΗ",
        "GESTELL", "RACK", "RACK", "ZASOBNIK", "ПУСКОВА";
    rack_missiles: "Missiles", "导弹数", "飛彈數", "ミサイル数", "미사일 수",
        "Misiles", "Ракеты", "Mísseis", "Πύραυλοι",
        "Raketen", "Missiles", "Missiles", "Rakiety", "Ракети";
    rack_missiles_help: "How many each rack holds.", "每个挂架装载的数量。", "每個掛架裝載的數量。", "ラック1基の搭載数です。", "랙 하나에 싣는 수입니다.",
        "Cuántos lleva cada contenedor.", "Сколько помещается в каждой пусковой.", "Quantos cada lançador leva.", "Πόσους χωράει κάθε βάση.",
        "Wie viele jedes Gestell fasst.", "Le nombre contenu dans chaque rack.", "Le nombre contenu dans chaque rack.", "Ile mieści każdy zasobnik.", "Скільки вміщує кожна пускова.";
    rack_salvo: "Salvo size", "齐射数", "齊射數", "一斉射の数", "일제 사격 수",
        "Tamaño de salva", "Размер залпа", "Tamanho da salva", "Μέγεθος ομοβροντίας",
        "Salvengröße", "Taille de salve", "Taille de salve", "Wielkość salwy", "Розмір залпу";
    rack_salvo_help: "Missiles one press fires.", "按一次发射的导弹数。", "按一次發射的飛彈數。", "1回の操作で撃つミサイルの数です。", "한 번 눌러 발사하는 미사일 수입니다.",
        "Misiles que dispara una pulsación.", "Ракет за одно нажатие.", "Mísseis disparados a cada toque.", "Πύραυλοι που εκτοξεύει ένα πάτημα.",
        "Raketen pro Tastendruck.", "Missiles tirés par pression.", "Missiles tirés par pression.", "Rakiety odpalane jednym wciśnięciem.", "Ракет за одне натискання.";
    rack_salvo_gap: "Salvo gap", "齐射间隔", "齊射間隔", "発射間隔", "발사 간격",
        "Intervalo de salva", "Интервал в залпе", "Intervalo da salva", "Διάστημα ομοβροντίας",
        "Salvenabstand", "Intervalle de salve", "Intervalle de salve", "Odstęp w salwie", "Інтервал у залпі";
    rack_salvo_gap_help: "Seconds between the missiles of a salvo.", "同一次齐射中两枚导弹的间隔（秒）。", "同一次齊射中兩枚飛彈的間隔（秒）。", "一斉射のミサイルの間隔（秒）です。", "일제 사격에서 미사일 사이의 간격(초)입니다.",
        "Segundos entre los misiles de una salva.", "Секунды между ракетами залпа.", "Segundos entre os mísseis de uma salva.", "Δευτερόλεπτα ανάμεσα στους πυραύλους μιας ομοβροντίας.",
        "Sekunden zwischen den Raketen einer Salve.", "Secondes entre les missiles d'une salve.", "Secondes entre les missiles d'une salve.", "Sekundy między rakietami w salwie.", "Секунди між ракетами залпу.";
    launch_point: "Launch point", "发射点", "發射點", "発射位置", "발사 위치",
        "Punto de lanzamiento", "Точка пуска", "Ponto de lançamento", "Σημείο εκτόξευσης",
        "Abschusspunkt", "Point de lancement", "Point de lancement", "Punkt startu", "Точка пуску";
    launch_point_help: "Where the missiles leave from, in metres in the model's frame. A model with its own missiles launches from those.", "导弹飞出的位置，以模型坐标计（米）。模型自带导弹时从各导弹处发射。", "飛彈飛出的位置，以模型座標計（公尺）。模型自帶飛彈時從各飛彈處發射。", "ミサイルが出る位置です。モデル座標のメートル単位です。ミサイルを持つモデルは各ミサイルの位置から撃ちます。", "미사일이 나가는 위치로, 모델 좌표의 미터 단위입니다. 미사일이 있는 모델은 각 미사일 위치에서 발사합니다.",
        "De dónde salen los misiles, en metros en el sistema del modelo. Un modelo con sus propios misiles lanza desde ellos.", "Откуда стартуют ракеты, в метрах в системе модели. Модель со своими ракетами пускает их с них.", "De onde os mísseis saem, em metros no referencial do modelo. Um modelo com mísseis próprios lança a partir deles.", "Από πού φεύγουν οι πύραυλοι, σε μέτρα στο σύστημα του μοντέλου. Ένα μοντέλο με δικούς του πυραύλους εκτοξεύει από εκείνους.",
        "Wo die Raketen starten, in Metern im Modellraum. Ein Modell mit eigenen Raketen startet von diesen.", "L'endroit d'où partent les missiles, en mètres dans le repère du modèle. Un modèle avec ses propres missiles lance depuis ceux-ci.", "L'endroit d'où partent les missiles, en mètres dans le repère du modèle. Un modèle avec ses propres missiles lance depuis ceux-ci.", "Skąd startują rakiety, w metrach w układzie modelu. Model z własnymi rakietami odpala z nich.", "Звідки стартують ракети, в метрах у системі моделі. Модель із власними ракетами пускає з них.";
    no_rack_mounts: "No ticked mod gives a machine rack mounts, so the hangar won't offer this rack.", "已勾选的模组都没有给任何机体提供挂架安装点，机库不会提供此挂架。", "已勾選的模組都沒有給任何機體提供掛架安裝點，機庫不會提供此掛架。", "チェックしたMODには機体にラックのマウントを与えるものがないため、格納庫にこのラックは出ません。", "선택한 모드 중 기체에 랙 마운트를 주는 것이 없어 격납고에 이 랙이 나오지 않습니다.",
        "Ningún mod marcado da monturas de contenedor a una máquina, así que el hangar no ofrecerá este contenedor.", "Ни один включённый мод не даёт машине крепления пусковых, поэтому ангар не предложит эту пусковую.", "Nenhum mod marcado dá suportes de lançador a uma máquina, então o hangar não vai oferecer este.", "Κανένα επιλεγμένο mod δεν δίνει σε μηχάνημα βάσεις, οπότε το υπόστεγο δεν θα προσφέρει αυτή τη βάση.",
        "Kein angehakter Mod gibt einer Maschine Gestellhalterungen, der Hangar bietet dieses Gestell daher nicht an.", "Aucun mod coché ne donne d'attaches de rack à une machine, le hangar ne proposera donc pas ce rack.", "Aucun mod coché ne donne d'attaches de rack à une machine, le hangar ne proposera donc pas ce rack.", "Żaden zaznaczony mod nie daje maszynie mocowań, więc hangar nie zaproponuje tego zasobnika.", "Жоден позначений мод не дає машині кріплень пускових, тож ангар не запропонує цю пускову.";
    rack_kind_help: "What the rack fires.", "挂架发射什么。", "掛架發射什麼。", "ラックが撃つものです。", "랙이 발사하는 것입니다.",
        "Lo que dispara el contenedor.", "Чем стреляет пусковая.", "O que o lançador dispara.", "Αυτό που εκτοξεύει η βάση.",
        "Was das Gestell verschießt.", "Ce que tire le rack.", "Ce que tire le rack.", "Czym strzela zasobnik.", "Чим стріляє пускова.";
    rack_speed_help: "Metres a second; for a missile, its top speed. Left alone, 250.", "米/秒；导弹为最高速度。不设置时为 250。", "公尺/秒；飛彈為最高速度。不設定時為 250。", "メートル毎秒。ミサイルは最高速度です。未設定なら 250 です。", "초당 미터. 미사일은 최고 속도입니다. 설정하지 않으면 250입니다.",
        "Metros por segundo; para un misil, su velocidad máxima. Sin tocar, 250.", "Метры в секунду; для ракеты — максимальная скорость. Без изменения 250.", "Metros por segundo; para um míssil, a velocidade máxima. Sem mexer, 250.", "Μέτρα το δευτερόλεπτο· για πύραυλο, η μέγιστη ταχύτητα. Αν δεν αλλάξει, 250.",
        "Meter pro Sekunde; bei Raketen die Höchstgeschwindigkeit. Unverändert 250.", "Mètres par seconde ; pour un missile, sa vitesse maximale. Non modifié, 250.", "Mètres par seconde ; pour un missile, sa vitesse maximale. Non modifié, 250.", "Metry na sekundę; dla rakiety prędkość maksymalna. Bez zmian 250.", "Метри за секунду; для ракети — максимальна швидкість. Без змін 250.";
    rack_burst_damage_help: "Damage at the middle of the burst. A rack's shot does no other damage.", "爆炸中心的伤害。挂架的弹体没有其他伤害。", "爆炸中心的傷害。掛架的彈體沒有其他傷害。", "爆発の中心でのダメージです。ラックの弾にはほかのダメージはありません。", "폭발 중심의 피해량입니다. 랙의 발사체는 다른 피해를 주지 않습니다.",
        "Daño en el centro de la explosión. El disparo de un contenedor no hace otro daño.", "Урон в центре взрыва. Другого урона выстрел пусковой не наносит.", "Dano no meio da explosão. O tiro de um lançador não causa outro dano.", "Ζημιά στο κέντρο της έκρηξης. Η βολή μιας βάσης δεν κάνει άλλη ζημιά.",
        "Schaden im Zentrum der Explosion. Ein Gestellschuss macht sonst keinen Schaden.", "Dégâts au centre de l'explosion. Un tir de rack n'en fait pas d'autres.", "Dégâts au centre de l'explosion. Un tir de rack n'en fait pas d'autres.", "Obrażenia w środku wybuchu. Strzał z zasobnika nie zadaje innych.", "Шкода в центрі вибуху. Іншої шкоди постріл пускової не завдає.";
    missile_accel_help: "Metres a second, each second, up to its top speed.", "每秒增加的速度（米/秒），直到最高速度。", "每秒增加的速度（公尺/秒），直到最高速度。", "最高速度まで1秒ごとに増える速度（m/s）です。", "최고 속도까지 매초 늘어나는 속도(m/s)입니다.",
        "Metros por segundo, cada segundo, hasta su velocidad máxima.", "Прирост в м/с за секунду до максимальной скорости.", "Metros por segundo, a cada segundo, até a velocidade máxima.", "Μέτρα το δευτερόλεπτο, κάθε δευτερόλεπτο, ως τη μέγιστη ταχύτητα.",
        "Meter pro Sekunde, je Sekunde, bis zur Höchstgeschwindigkeit.", "Mètres par seconde gagnés chaque seconde, jusqu'à sa vitesse maximale.", "Mètres par seconde gagnés chaque seconde, jusqu'à sa vitesse maximale.", "Metry na sekundę w każdej sekundzie, do prędkości maksymalnej.", "Метри за секунду щосекунди, до максимальної швидкості.";
    missile_launch_speed: "Launch speed", "发射初速", "發射初速", "発射初速", "발사 초속",
        "Velocidad de salida", "Стартовая скорость", "Velocidade de lançamento", "Ταχύτητα εκτόξευσης",
        "Abschussgeschwindigkeit", "Vitesse de lancement", "Vitesse de lancement", "Prędkość startowa", "Стартова швидкість";
    missile_launch_speed_help: "Metres a second as it leaves the rail.", "离轨时的速度（米/秒）。", "離軌時的速度（公尺/秒）。", "発射した瞬間の速度（m/s）です。", "발사되는 순간의 속도(m/s)입니다.",
        "Metros por segundo al dejar el raíl.", "Метры в секунду в момент схода с направляющей.", "Metros por segundo ao sair do trilho.", "Μέτρα το δευτερόλεπτο καθώς αφήνει τη ράγα.",
        "Meter pro Sekunde beim Verlassen der Schiene.", "Mètres par seconde en quittant le rail.", "Mètres par seconde en quittant le rail.", "Metry na sekundę przy zejściu z prowadnicy.", "Метри за секунду в момент сходу з напрямної.";
    missile_turn: "Turn rate", "转向速率", "轉向速率", "旋回速度", "선회율",
        "Velocidad de giro", "Скорость разворота", "Taxa de curva", "Ρυθμός στροφής",
        "Wenderate", "Vitesse de virage", "Vitesse de virage", "Szybkość skrętu", "Швидкість розвороту";
    missile_turn_help: "Degrees a second it can turn.", "每秒可转向的角度。", "每秒可轉向的角度。", "1秒間に曲がれる角度（度）です。", "초당 선회할 수 있는 각도입니다.",
        "Grados por segundo que puede girar.", "Градусы в секунду, на которые может повернуть.", "Graus por segundo que consegue virar.", "Μοίρες το δευτερόλεπτο που μπορεί να στρίψει.",
        "Grad pro Sekunde, die sie drehen kann.", "Degrés par seconde qu'il peut tourner.", "Degrés par seconde qu'il peut tourner.", "O ile stopni na sekundę może skręcić.", "На скільки градусів за секунду може повернути.";
    missile_fuel: "Fuel", "燃料", "燃料", "燃料", "연료",
        "Combustible", "Топливо", "Combustível", "Καύσιμο",
        "Treibstoff", "Carburant", "Carburant", "Paliwo", "Паливо";
    missile_fuel_help: "Seconds the motor burns.", "发动机工作的秒数。", "發動機運作的秒數。", "モーターが燃焼する秒数です。", "모터가 연소하는 시간(초)입니다.",
        "Segundos que arde el motor.", "Секунды работы двигателя.", "Segundos de queima do motor.", "Δευτερόλεπτα που καίει ο κινητήρας.",
        "Sekunden Brenndauer des Motors.", "Secondes de combustion du moteur.", "Secondes de combustion du moteur.", "Ile sekund pracuje silnik.", "Скільки секунд працює двигун.";
    missile_arm: "Arming distance", "解除保险距离", "解除保險距離", "信管作動距離", "신관 작동 거리",
        "Distancia de armado", "Дистанция взведения", "Distância de armar", "Απόσταση όπλισης",
        "Schärfungsdistanz", "Distance d'armement", "Distance d'armement", "Dystans uzbrajania", "Дистанція зведення";
    missile_arm_help: "Metres flown before it can burst.", "飞过这段距离（米）后才会爆炸。", "飛過這段距離（公尺）後才會爆炸。", "この距離（メートル）を飛ぶまで爆発しません。", "이 거리(미터)를 날아간 뒤에야 폭발합니다.",
        "Metros volados antes de poder estallar.", "Сколько метров пролетает, прежде чем может взорваться.", "Metros voados antes de poder explodir.", "Μέτρα πτήσης πριν μπορέσει να εκραγεί.",
        "Flugmeter, bevor sie explodieren kann.", "Mètres parcourus avant de pouvoir exploser.", "Mètres parcourus avant de pouvoir exploser.", "Ile metrów musi przelecieć, zanim może wybuchnąć.", "Скільки метрів пролітає, перш ніж може вибухнути.";
    missile_smoke: "Smoke trail", "尾烟", "尾煙", "噴煙", "연기 꼬리",
        "Estela de humo", "Дымный след", "Rastro de fumaça", "Ίχνος καπνού",
        "Rauchspur", "Traînée de fumée", "Traînée de fumée", "Smuga dymu", "Димовий слід";
    missile_smoke_help: "A trail of smoke behind the missile.", "导弹后方的烟迹。", "飛彈後方的煙跡。", "ミサイルの後ろに残る煙です。", "미사일 뒤에 남는 연기입니다.",
        "Una estela de humo tras el misil.", "Дымный шлейф за ракетой.", "Um rastro de fumaça atrás do míssil.", "Ένα ίχνος καπνού πίσω από τον πύραυλο.",
        "Eine Rauchspur hinter der Rakete.", "Une traînée de fumée derrière le missile.", "Une traînée de fumée derrière le missile.", "Smuga dymu za rakietą.", "Димовий шлейф за ракетою.";
    tracer_color: "Tracer colour", "曳光颜色", "曳光顏色", "曳光の色", "예광 색상",
        "Color de la traza", "Цвет трассера", "Cor do traçante", "Χρώμα τροχιοδεικτικού",
        "Leuchtspurfarbe", "Couleur du traçant", "Couleur du traçant", "Kolor smugacza", "Колір трасера";
    tracer_color_help: "The colour of the streak or beam. Left alone, the game's own.", "曳光或光束的颜色。不设置时使用游戏默认颜色。", "曳光或光束的顏色。不設定時使用遊戲預設顏色。", "曳光やビームの色です。未設定ならゲームの色になります。", "예광이나 빔의 색상입니다. 설정하지 않으면 게임 색상을 사용합니다.",
        "El color de la estela o el rayo. Sin tocar, el del juego.", "Цвет следа или луча. Без изменения — как в игре.", "A cor do risco ou feixe. Sem mexer, a do jogo.", "Το χρώμα της γραμμής ή της δέσμης. Αν δεν αλλάξει, του παιχνιδιού.",
        "Die Farbe von Leuchtspur oder Strahl. Unverändert die des Spiels.", "La couleur du trait ou du rayon. Non modifiée, celle du jeu.", "La couleur du trait ou du rayon. Non modifiée, celle du jeu.", "Kolor smugi lub wiązki. Bez zmian taki jak w grze.", "Колір сліду чи променя. Без змін — як у грі.";
    tracer_width: "Tracer width", "曳光宽度", "曳光寬度", "曳光の幅", "예광 너비",
        "Ancho de la traza", "Ширина трассера", "Largura do traçante", "Πλάτος τροχιοδεικτικού",
        "Leuchtspurbreite", "Largeur du traçant", "Largeur du traçant", "Szerokość smugacza", "Ширина трасера";
    tracer_width_help: "Times the game's streak width.", "游戏曳光宽度的倍数。", "遊戲曳光寬度的倍數。", "ゲームの曳光の幅に対する倍率です。", "게임 예광 너비의 배수입니다.",
        "Multiplica el ancho de la estela del juego.", "Множитель ширины следа игры.", "Multiplica a largura do risco do jogo.", "Πολλαπλασιαστής του πλάτους της γραμμής του παιχνιδιού.",
        "Vielfaches der Leuchtspurbreite des Spiels.", "Multiplicateur de la largeur du trait du jeu.", "Multiplicateur de la largeur du trait du jeu.", "Mnożnik szerokości smugi z gry.", "Множник ширини сліду гри.";
    tracer_length: "Tracer length", "曳光长度", "曳光長度", "曳光の長さ", "예광 길이",
        "Longitud de la traza", "Длина трассера", "Comprimento do traçante", "Μήκος τροχιοδεικτικού",
        "Leuchtspurlänge", "Longueur du traçant", "Longueur du traçant", "Długość smugacza", "Довжина трасера";
    tracer_length_help: "Times the game's streak length.", "游戏曳光长度的倍数。", "遊戲曳光長度的倍數。", "ゲームの曳光の長さに対する倍率です。", "게임 예광 길이의 배수입니다.",
        "Multiplica la longitud de la estela del juego.", "Множитель длины следа игры.", "Multiplica o comprimento do risco do jogo.", "Πολλαπλασιαστής του μήκους της γραμμής του παιχνιδιού.",
        "Vielfaches der Leuchtspurlänge des Spiels.", "Multiplicateur de la longueur du trait du jeu.", "Multiplicateur de la longueur du trait du jeu.", "Mnożnik długości smugi z gry.", "Множник довжини сліду гри.";
    reset: "Reset", "重置", "重設", "リセット", "초기화",
        "Restablecer", "Сбросить", "Redefinir", "Επαναφορά",
        "Zurücksetzen", "Réinitialiser", "Réinitialiser", "Resetuj", "Скинути";
    reset_hover: "Leave this to the game", "交给游戏决定", "交給遊戲決定", "ゲームの既定値に任せます", "게임에 맡깁니다",
        "Dejar que decida el juego", "Оставить на усмотрение игры", "Deixar por conta do jogo", "Να το αποφασίζει το παιχνίδι",
        "Dem Spiel überlassen", "Laisser le jeu décider", "Laisser le jeu décider", "Zostaw to grze", "Залишити на розсуд гри";
    default_value: "default", "默认", "預設", "既定", "기본",
        "por defecto", "по умолчанию", "padrão", "προεπιλογή",
        "Standard", "par défaut", "par défaut", "domyślne", "типово";
    outside_range: "Outside the allowed range", "超出允许范围", "超出允許範圍", "許可された範囲外です", "허용 범위를 벗어났습니다",
        "Fuera del rango permitido", "Вне допустимого диапазона", "Fora do intervalo permitido", "Εκτός επιτρεπτού εύρους",
        "Außerhalb des erlaubten Bereichs", "Hors de la plage autorisée", "Hors de la plage autorisée", "Poza dozwolonym zakresem", "Поза допустимим діапазоном";
    rounds_a_minute_help: "Rounds a minute.", "每分钟发射的弹数。", "每分鐘發射的彈數。", "1分あたりの発射数。", "분당 발사 수.",
        "Disparos por minuto.", "Выстрелов в минуту.", "Tiros por minuto.", "Βολές ανά λεπτό.",
        "Schuss pro Minute.", "Coups par minute.", "Coups par minute.", "Strzały na minutę.", "Пострілів за хвилину.";
    input_unit: "Input unit", "输入单位", "輸入單位", "入力単位", "입력 단위",
        "Unidad de entrada", "Единица ввода", "Unidade de entrada", "Μονάδα εισαγωγής",
        "Eingabeeinheit", "Unité de saisie", "Unité de saisie", "Jednostka", "Одиниця введення";
    input_unit_hover: "The unit you type the fire rate in. The file always holds rounds a second.", "输入射速时使用的单位。文件中始终以每秒发数保存。", "輸入射速時使用的單位。檔案中一律以每秒發數儲存。", "発射速度を入力する単位です。ファイルには常に毎秒の値が保存されます。", "발사 속도를 입력할 단위입니다. 파일에는 항상 초당 발사 수로 저장됩니다.",
        "La unidad en la que escribes la cadencia. El archivo siempre guarda disparos por segundo.", "Единица, в которой вы вводите скорострельность. В файле всегда хранятся выстрелы в секунду.", "A unidade em que você digita a cadência. O arquivo sempre guarda tiros por segundo.", "Η μονάδα στην οποία πληκτρολογείτε τον ρυθμό βολής. Το αρχείο κρατά πάντα βολές ανά δευτερόλεπτο.",
        "Die Einheit, in der du die Feuerrate eingibst. Die Datei speichert immer Schuss pro Sekunde.", "L'unité de saisie de la cadence. Le fichier contient toujours des coups par seconde.", "L'unité de saisie de la cadence. Le fichier contient toujours des coups par seconde.", "Jednostka, w której wpisujesz szybkostrzelność. Plik zawsze przechowuje strzały na sekundę.", "Одиниця, в якій ви вводите скорострільність. У файлі завжди постріли за секунду.";
    per_second: "per second", "每秒", "每秒", "毎秒", "초당",
        "por segundo", "в секунду", "por segundo", "ανά δευτερόλεπτο",
        "pro Sekunde", "par seconde", "par seconde", "na sekundę", "за секунду";
    held_with: "Held with", "持握方式", "持握方式", "持ち方", "파지 방식",
        "Se sostiene con", "Хват", "Empunhada com", "Κράτημα με",
        "Haltung", "Tenue", "Tenue", "Chwyt", "Хват";
    one_hand: "One hand", "单手", "單手", "片手", "한 손",
        "Una mano", "Одна рука", "Uma mão", "Ένα χέρι",
        "Eine Hand", "Une main", "Une main", "Jedna ręka", "Одна рука";
    two_hands: "Two hands", "双手", "雙手", "両手", "양손",
        "Dos manos", "Две руки", "Duas mãos", "Δύο χέρια",
        "Zwei Hände", "Deux mains", "Deux mains", "Dwie ręce", "Дві руки";
    two_hand_note: "Scope on the right mouse button. Numbers you haven't set take the two-handed defaults.", "右键开镜。未设置的数值采用双手武器默认值。", "右鍵開鏡。未設定的數值採用雙手武器預設值。", "右クリックでスコープ。未設定の値は両手持ちの既定値になります。", "오른쪽 마우스 버튼으로 조준경을 봅니다. 설정하지 않은 값은 양손 기본값을 사용합니다.",
        "Mira con el botón derecho. Los números que no definas toman los valores de dos manos.", "Прицел на правой кнопке мыши. Незаданные значения берутся по умолчанию для двуручного.", "Luneta no botão direito. Os números que você não definir usam os padrões de duas mãos.", "Διόπτρα με το δεξί κουμπί. Όσοι αριθμοί δεν οριστούν παίρνουν τις προεπιλογές δύο χεριών.",
        "Zielfernrohr auf der rechten Maustaste. Nicht gesetzte Werte nehmen die Zweihand-Standards.", "Visée au clic droit. Les valeurs non définies prennent celles à deux mains.", "Visée au clic droit. Les valeurs non définies prennent celles à deux mains.", "Celownik pod prawym przyciskiem myszy. Nieustawione wartości przyjmują domyślne dla broni dwuręcznej.", "Приціл на правій кнопці миші. Незадані значення беруться як для дворучної.";
    one_hand_note: "Numbers you haven't set take the one-handed defaults.", "未设置的数值采用单手武器默认值。", "未設定的數值採用單手武器預設值。", "未設定の値は片手持ちの既定値になります。", "설정하지 않은 값은 한 손 기본값을 사용합니다.",
        "Los números que no definas toman los valores de una mano.", "Незаданные значения берутся по умолчанию для одноручного.", "Os números que você não definir usam os padrões de uma mão.", "Όσοι αριθμοί δεν οριστούν παίρνουν τις προεπιλογές ενός χεριού.",
        "Nicht gesetzte Werte nehmen die Einhand-Standards.", "Les valeurs non définies prennent celles à une main.", "Les valeurs non définies prennent celles à une main.", "Nieustawione wartości przyjmują domyślne dla broni jednoręcznej.", "Незадані значення беруться як для одноручної.";
    no_second_hand: "This mod doesn't say where the left hand and the shoulder butt go. Check how it looks in the game.", "此模组未指定左手和枪托抵肩的位置。请在游戏中检查外观。", "此模組未指定左手和槍托抵肩的位置。請在遊戲中檢查外觀。", "このMODは左手と銃床の位置を指定していません。ゲーム内で見た目を確認してください。", "이 모드는 왼손과 개머리판이 닿는 위치를 지정하지 않았습니다. 게임에서 어떻게 보이는지 확인하세요.",
        "Este mod no indica dónde van la mano izquierda y la culata. Comprueba cómo se ve en el juego.", "В этом моде не указано, где левая рука и приклад. Проверьте, как это выглядит в игре.", "Este mod não informa onde ficam a mão esquerda e a coronha. Confira a aparência no jogo.", "Αυτό το mod δεν ορίζει πού μπαίνουν το αριστερό χέρι και ο υποκόπανος. Ελέγξτε πώς φαίνεται στο παιχνίδι.",
        "Dieser Mod gibt nicht an, wo linke Hand und Schulterstütze liegen. Prüfe das Aussehen im Spiel.", "Ce mod n'indique pas la position de la main gauche et de la crosse. Vérifiez le rendu en jeu.", "Ce mod n'indique pas la position de la main gauche et de la crosse. Vérifiez le rendu en jeu.", "Ten mod nie określa miejsca lewej ręki i kolby. Sprawdź, jak to wygląda w grze.", "Мод не задає положення лівої руки й приклада. Перевірте, як це виглядає в грі.";
    fire_selector: "Fire selector", "射击模式", "射擊模式", "射撃モード", "사격 선택기",
        "Selector de tiro", "Переводчик огня", "Seletor de tiro", "Επιλογέας βολής",
        "Feuerwahlhebel", "Sélecteur de tir", "Sélecteur de tir", "Przełącznik ognia", "Перемикач вогню";
    fire_selector_help: "The positions the gun's fire selector has.", "枪械快慢机可用的档位。", "槍械快慢機可用的檔位。", "銃のセレクターで選べるモード。", "총기 사격 선택기의 위치들입니다.",
        "Las posiciones del selector de tiro del arma.", "Положения переводчика огня оружия.", "As posições do seletor de tiro da arma.", "Οι θέσεις του επιλογέα βολής του όπλου.",
        "Die Stellungen des Feuerwahlhebels der Waffe.", "Les positions du sélecteur de tir de l'arme.", "Les positions du sélecteur de tir de l'arme.", "Pozycje przełącznika ognia broni.", "Положення перемикача вогню зброї.";
    alternate_fire: "Alternate fire", "副武器开火", "副武器開火", "副兵装射撃", "보조 사격",
        "Disparo alternativo", "Альтернативный огонь", "Disparo alternativo", "Εναλλακτική βολή",
        "Alternativfeuer", "Tir alternatif", "Tir alternatif", "Ogień alternatywny", "Альтернативний вогонь";
    alternate_fire_help: "Alternate fire on G. The game gives it to a gun only while points.muzzle2 is in its file. It fires from that point.", "按 G 发射的副武器。只有文件中存在 points.muzzle2 时游戏才会赋予它。炮弹从该点射出。", "按 G 發射的副武器。只有檔案中存在 points.muzzle2 時遊戲才會賦予它。砲彈從該點射出。", "G キーで切り替える副兵装。ファイルに points.muzzle2 があるときだけゲームが付与します。弾はその点から発射されます。", "G 키의 보조 사격입니다. 게임은 파일에 points.muzzle2가 있을 때만 총기에 이를 부여하며, 그 지점에서 발사됩니다.",
        "Disparo alternativo con G. El juego lo da a un arma solo mientras points.muzzle2 esté en su archivo. Dispara desde ese punto.", "Альтернативный огонь на G. Игра даёт его оружию, только пока в файле есть points.muzzle2. Стрельба идёт из этой точки.", "Disparo alternativo na tecla G. O jogo só o concede à arma enquanto points.muzzle2 estiver no arquivo dela. Dispara desse ponto.", "Εναλλακτική βολή με G. Το παιχνίδι τη δίνει σε όπλο μόνο όσο υπάρχει points.muzzle2 στο αρχείο του. Βάλλει από αυτό το σημείο.",
        "Alternativfeuer auf G. Das Spiel gibt es einer Waffe nur, solange points.muzzle2 in ihrer Datei steht. Es feuert von diesem Punkt.", "Tir alternatif sur G. Le jeu ne l'accorde à une arme que si points.muzzle2 est dans son fichier. Il part de ce point.", "Tir alternatif sur G. Le jeu ne l'accorde à une arme que si points.muzzle2 est dans son fichier. Il part de ce point.", "Ogień alternatywny pod G. Gra daje go broni tylko, gdy w jej pliku jest points.muzzle2. Strzela z tego punktu.", "Альтернативний вогонь на G. Гра дає його зброї, лише поки в її файлі є points.muzzle2. Стріляє з цієї точки.";
    alternate_fire_point: "Alternate fire point", "副武器发射点", "副武器發射點", "副兵装の発射点", "보조 사격 지점",
        "Punto de disparo alternativo", "Точка альтернативного огня", "Ponto do disparo alternativo", "Σημείο εναλλακτικής βολής",
        "Punkt für Alternativfeuer", "Point de tir alternatif", "Point de tir alternatif", "Punkt ognia alternatywnego", "Точка альтернативного вогню";
    alternate_fire_point_help: "Where alternate fire shoots from, in the gun's own frame. It starts at the main muzzle.", "副武器的射出位置，使用枪械自身坐标系。初始位于主炮口。", "副武器的射出位置，使用槍械自身座標系。初始位於主砲口。", "副兵装が発射される位置（銃自身の座標）。最初は主砲口にあります。", "보조 사격이 발사되는 위치로, 총기 자체 좌표계를 사용합니다. 주 총구에서 시작합니다.",
        "Desde dónde dispara el modo alternativo, en el sistema del arma. Empieza en la boca principal.", "Откуда стреляет альтернативный огонь, в координатах самого оружия. Изначально — у основного дула.", "De onde sai o disparo alternativo, no referencial da própria arma. Começa na boca principal.", "Από πού βάλλει η εναλλακτική βολή, στο σύστημα του όπλου. Ξεκινά από το κύριο στόμιο.",
        "Von wo das Alternativfeuer schießt, im Koordinatensystem der Waffe. Beginnt an der Hauptmündung.", "D'où part le tir alternatif, dans le repère de l'arme. Il commence à la bouche principale.", "D'où part le tir alternatif, dans le repère de l'arme. Il commence à la bouche principale.", "Skąd strzela ogień alternatywny, w układzie broni. Zaczyna się przy głównym wylocie lufy.", "Звідки б'є альтернативний вогонь, у координатах зброї. Спочатку — біля головного дула.";
    scope_zoom: "Scope zoom", "瞄准镜倍率", "瞄準鏡倍率", "スコープ倍率", "조준경 배율",
        "Aumento de mira", "Кратность прицела", "Zoom da luneta", "Ζουμ διόπτρας",
        "Zoomstufen", "Zoom de la lunette", "Zoom de la lunette", "Przybliżenie celownika", "Кратність прицілу";
    scope_help: "1 to 4 zoom levels, 2 to 30. Z steps through them.", "1 到 4 档倍率，每档 2 到 30。按 Z 切换。", "1 到 4 段倍率，每段 2 到 30。按 Z 切換。", "倍率は1～4段階、各2～30。Zキーで切り替えます。", "1~4단계 배율, 각 2~30. Z 키로 전환합니다.",
        "De 1 a 4 niveles de aumento, de 2 a 30. Z los recorre.", "От 1 до 4 уровней кратности, от 2 до 30. Z переключает их.", "De 1 a 4 níveis de zoom, de 2 a 30. Z alterna entre eles.", "1 έως 4 επίπεδα ζουμ, από 2 έως 30. Το Z τα εναλλάσσει.",
        "1 bis 4 Zoomstufen, 2 bis 30. Z schaltet sie durch.", "1 à 4 niveaux de zoom, de 2 à 30. Z les fait défiler.", "1 à 4 niveaux de zoom, de 2 à 30. Z les fait défiler.", "Od 1 do 4 poziomów, od 2 do 30. Z je przełącza.", "Від 1 до 4 рівнів кратності, від 2 до 30. Z перемикає їх.";
    remove: "Remove", "移除", "移除", "削除", "제거",
        "Quitar", "Убрать", "Remover", "Αφαίρεση",
        "Entfernen", "Retirer", "Retirer", "Usuń", "Прибрати";
    add_level: "Add level", "添加档位", "新增段位", "段階を追加", "단계 추가",
        "Añadir nivel", "Добавить уровень", "Adicionar nível", "Προσθήκη επιπέδου",
        "Stufe hinzufügen", "Ajouter un niveau", "Ajouter un niveau", "Dodaj poziom", "Додати рівень";
    sound_fire: "Fire", "开火", "開火", "射撃", "발사",
        "Disparo", "Выстрел", "Disparo", "Βολή",
        "Schuss", "Tir", "Tir", "Strzał", "Постріл";
    sound_fire_help: "Heard once a shot.", "每次射击播放一次。", "每次射擊播放一次。", "1発ごとに1回鳴ります。", "한 발 쏠 때마다 한 번 재생됩니다.",
        "Suena una vez por disparo.", "Звучит при каждом выстреле.", "Toca uma vez a cada tiro.", "Ακούγεται μία φορά ανά βολή.",
        "Einmal pro Schuss zu hören.", "Joué à chaque tir.", "Joué à chaque tir.", "Słychać raz na strzał.", "Лунає раз на постріл.";
    sound_reload: "Reload", "装填", "裝填", "リロード", "재장전",
        "Recarga", "Перезарядка", "Recarga", "Επαναγέμιση",
        "Nachladen", "Rechargement", "Rechargement", "Przeładowanie", "Перезаряджання";
    sound_reload_help: "Heard as the magazine change starts.", "开始更换弹匣时播放。", "開始更換彈匣時播放。", "マガジン交換の開始時に鳴ります。", "탄창 교체가 시작될 때 재생됩니다.",
        "Suena al empezar el cambio de cargador.", "Звучит в начале смены магазина.", "Toca quando começa a troca do carregador.", "Ακούγεται όταν αρχίζει η αλλαγή γεμιστήρα.",
        "Zu hören, wenn der Magazinwechsel beginnt.", "Joué au début du changement de chargeur.", "Joué au début du changement de chargeur.", "Słychać na początku zmiany magazynka.", "Лунає на початку заміни магазина.";
    games_own: "Game's own", "游戏默认", "遊戲預設", "ゲーム標準", "게임 기본",
        "Del juego", "Из игры", "Do jogo", "Του παιχνιδιού",
        "Spielstandard", "Celui du jeu", "Celui du jeu", "Z gry", "З гри";
    copied_on_save: "\nCopied into the mod when you save.", "\n保存时复制到模组中。", "\n儲存時複製到模組中。", "\n保存時にMODへコピーされます。", "\n저장할 때 모드로 복사됩니다.",
        "\nSe copia al mod al guardar.", "\nСкопируется в мод при сохранении.", "\nCopiado para o mod ao salvar.", "\nΑντιγράφεται στο mod κατά την αποθήκευση.",
        "\nWird beim Speichern in den Mod kopiert.", "\nCopié dans le mod à l'enregistrement.", "\nCopié dans le mod à l'enregistrement.", "\nZostanie skopiowany do moda przy zapisie.", "\nСкопіюється в мод під час збереження.";
    choose_file: "Choose file…", "选择文件…", "選擇檔案…", "ファイル選択…", "파일 선택…",
        "Elegir archivo…", "Выбрать файл…", "Escolher arquivo…", "Επιλογή αρχείου…",
        "Datei wählen…", "Choisir un fichier…", "Choisir un fichier…", "Wybierz plik…", "Вибрати файл…";
    choose_file_hover: "An .ogg, .wav or .mp3 of your own", "你自己的 .ogg、.wav 或 .mp3 文件", "你自己的 .ogg、.wav 或 .mp3 檔案", "手持ちの .ogg、.wav、.mp3", "직접 가진 .ogg, .wav 또는 .mp3 파일",
        "Un .ogg, .wav o .mp3 tuyo", "Свой файл .ogg, .wav или .mp3", "Um .ogg, .wav ou .mp3 seu", "Δικό σας .ogg, .wav ή .mp3",
        "Eine eigene .ogg, .wav oder .mp3", "Un de vos .ogg, .wav ou .mp3", "Un de vos .ogg, .wav ou .mp3", "Własny .ogg, .wav lub .mp3", "Власний .ogg, .wav або .mp3";
    sounds_note_own: "A file you choose is checked, then copied into the mod when you save.", "你选择的文件会先经过检查，保存时复制到模组中。", "你選擇的檔案會先經過檢查，儲存時複製到模組中。", "選んだファイルは確認後、保存時にMODへコピーされます。", "선택한 파일은 검사를 거친 뒤 저장할 때 모드로 복사됩니다.",
        "El archivo que elijas se comprueba y se copia al mod al guardar.", "Выбранный файл проверяется и при сохранении копируется в мод.", "O arquivo escolhido é verificado e copiado para o mod ao salvar.", "Το αρχείο που επιλέγετε ελέγχεται και αντιγράφεται στο mod κατά την αποθήκευση.",
        "Eine gewählte Datei wird geprüft und beim Speichern in den Mod kopiert.", "Le fichier choisi est vérifié, puis copié dans le mod à l'enregistrement.", "Le fichier choisi est vérifié, puis copié dans le mod à l'enregistrement.", "Wybrany plik jest sprawdzany i kopiowany do moda przy zapisie.", "Вибраний файл перевіряється й копіюється в мод під час збереження.";
    sounds_note: "The menu has the game's sounds that the modding kit names. A file you choose is checked, then copied into the mod when you save.", "菜单中列出的是模组工具包里提到的游戏音效。你选择的文件会先经过检查，保存时复制到模组中。", "選單中列出的是模組工具包裡提到的遊戲音效。你選擇的檔案會先經過檢查，儲存時複製到模組中。", "メニューにはモッディングキットに記載されたゲーム内の音があります。選んだファイルは確認後、保存時にMODへコピーされます。", "메뉴에는 모딩 키트에 나온 게임 사운드가 있습니다. 선택한 파일은 검사를 거친 뒤 저장할 때 모드로 복사됩니다.",
        "El menú incluye los sonidos del juego que nombra el kit de modding. El archivo que elijas se comprueba y se copia al mod al guardar.", "В меню есть звуки игры, перечисленные в наборе для моддинга. Выбранный файл проверяется и при сохранении копируется в мод.", "O menu traz os sons do jogo citados pelo kit de modding. O arquivo escolhido é verificado e copiado para o mod ao salvar.", "Το μενού έχει τους ήχους του παιχνιδιού που αναφέρει το κιτ modding. Το αρχείο που επιλέγετε ελέγχεται και αντιγράφεται στο mod κατά την αποθήκευση.",
        "Das Menü enthält die vom Modding-Kit genannten Spielsounds. Eine gewählte Datei wird geprüft und beim Speichern in den Mod kopiert.", "Le menu propose les sons du jeu cités par le kit de modding. Le fichier choisi est vérifié, puis copié dans le mod à l'enregistrement.", "Le menu propose les sons du jeu cités par le kit de modding. Le fichier choisi est vérifié, puis copié dans le mod à l'enregistrement.", "Menu zawiera dźwięki gry wymienione w zestawie moddingowym. Wybrany plik jest sprawdzany i kopiowany do moda przy zapisie.", "У меню є звуки гри, названі в наборі для модингу. Вибраний файл перевіряється й копіюється в мод під час збереження.";
    style: "Style", "类型", "類型", "タイプ", "유형",
        "Estilo", "Тип", "Estilo", "Τύπος",
        "Typ", "Style", "Style", "Styl", "Тип";
    style_help: "plates: reactive plates fire when a block would break.\nedged: the bash cuts.", "反应装甲：格挡即将被击破时触发反应装甲板。\n刃缘：盾击带有切割效果。", "反應裝甲：格擋即將被擊破時觸發反應裝甲板。\n刃緣：盾擊帶有切割效果。", "リアクティブ装甲：ガードが破られそうになると装甲板が作動します。\n刃付き：シールドバッシュが斬撃になります。", "반응 장갑: 방어가 깨질 상황이 되면 반응 장갑판이 발동합니다.\n날카로운 날: 방패 강타에 절단 효과가 붙습니다.",
        "plates: las placas reactivas saltan cuando un bloqueo está a punto de romperse.\nedged: el golpe corta.", "реактивная броня: реактивные пластины срабатывают, когда блок вот-вот пробьют.\nс кромкой: удар щитом режет.", "plates: placas reativas disparam quando um bloqueio está para ser rompido.\nedged: o golpe corta.", "plates: οι αντιδραστικές πλάκες ενεργοποιούνται όταν η άμυνα πάει να σπάσει.\nedged: το χτύπημα κόβει.",
        "plates: Reaktivplatten lösen aus, wenn ein Block zu brechen droht.\nedged: der Schlag schneidet.", "plates : les plaques réactives se déclenchent quand un blocage va céder.\nedged : le coup tranche.", "plates : les plaques réactives se déclenchent quand un blocage va céder.\nedged : le coup tranche.", "plates: płyty reaktywne odpalają, gdy blok ma zostać przełamany.\nedged: uderzenie tnie.", "реактивна броня: реактивні пластини спрацьовують, коли блок от-от проб'ють.\nіз лезом: удар щитом ріже.";
    style_plates: "plates", "反应装甲", "反應裝甲", "リアクティブ装甲", "반응 장갑",
        "plates", "реактивная броня", "plates", "plates",
        "plates", "plates", "plates", "plates", "реактивна броня";
    style_edged: "edged", "刃缘", "刃緣", "刃付き", "날카로운 날",
        "edged", "с кромкой", "edged", "edged",
        "edged", "edged", "edged", "edged", "із лезом";
    plates: "Plates", "装甲板数", "裝甲板數", "装甲板の数", "장갑판",
        "Placas", "Пластины", "Placas", "Πλάκες",
        "Platten", "Plaques", "Plaques", "Płyty", "Пластини";
    plates_help: "Charges. Only for the plates style.", "可用次数。仅用于反应装甲类型。", "可用次數。僅用於反應裝甲類型。", "使用回数。リアクティブ装甲タイプのみ。", "충전 횟수. 반응 장갑 유형에만 해당합니다.",
        "Cargas. Solo para el estilo plates.", "Заряды. Только для реактивной брони.", "Cargas. Somente para o estilo plates.", "Γομώσεις. Μόνο για τον τύπο plates.",
        "Ladungen. Nur für den Typ plates.", "Charges. Uniquement pour le style plates.", "Charges. Uniquement pour le style plates.", "Ładunki. Tylko dla stylu plates.", "Заряди. Лише для реактивної броні.";
    block_lift: "Block lift", "格挡抬高", "格擋抬高", "ガード時の持ち上げ", "방어 높이",
        "Elevación al bloquear", "Подъём при блоке", "Elevação no bloqueio", "Ύψωση άμυνας",
        "Blockhöhe", "Levée de blocage", "Levée de blocage", "Uniesienie bloku", "Підняття в блоці";
    block_lift_help: "Metres the block pose lifts the shield. The Jian's is 1.4.", "格挡姿势将盾牌抬高的米数。Jian 的值为 1.4。", "格擋姿勢將盾牌抬高的公尺數。Jian 的值為 1.4。", "ガード姿勢でシールドを持ち上げる高さ（メートル）。Jian は 1.4。", "방어 자세에서 방패를 들어 올리는 높이(미터). Jian은 1.4입니다.",
        "Metros que la pose de bloqueo sube el escudo. La del Jian es 1.4.", "На сколько метров стойка блока поднимает щит. У Jian — 1.4.", "Metros que a pose de bloqueio levanta o escudo. O do Jian é 1.4.", "Πόσα μέτρα σηκώνει την ασπίδα η στάση άμυνας. Του Jian είναι 1.4.",
        "Meter, um die die Blockhaltung den Schild anhebt. Beim Jian sind es 1.4.", "Mètres dont la garde relève le bouclier. Celui du Jian est de 1.4.", "Mètres dont la garde relève le bouclier. Celui du Jian est de 1.4.", "O ile metrów postawa bloku unosi tarczę. U Jian to 1.4.", "На скільки метрів стійка блоку піднімає щит. У Jian — 1.4.";

    // The gun's numbers.
    stat_rate: "Fire rate", "射速", "射速", "発射速度", "발사 속도",
        "Cadencia", "Скорострельность", "Cadência", "Ρυθμός βολής",
        "Feuerrate", "Cadence", "Cadence", "Szybkostrzelność", "Скорострільність";
    stat_rate_help: "Rounds a second.", "每秒发射的弹数。", "每秒發射的彈數。", "1秒あたりの発射数。", "초당 발사 수.",
        "Disparos por segundo.", "Выстрелов в секунду.", "Tiros por segundo.", "Βολές ανά δευτερόλεπτο.",
        "Schuss pro Sekunde.", "Coups par seconde.", "Coups par seconde.", "Strzały na sekundę.", "Пострілів за секунду.";
    stat_damage: "Damage", "伤害", "傷害", "ダメージ", "피해량",
        "Daño", "Урон", "Dano", "Ζημιά",
        "Schaden", "Dégâts", "Dégâts", "Obrażenia", "Шкода";
    stat_damage_help: "Damage of each projectile.", "每个弹丸的伤害。", "每個彈丸的傷害。", "弾1発ごとのダメージ。", "발사체 하나당 피해량.",
        "Daño de cada proyectil.", "Урон каждого снаряда.", "Dano de cada projétil.", "Ζημιά κάθε βλήματος.",
        "Schaden je Projektil.", "Dégâts de chaque projectile.", "Dégâts de chaque projectile.", "Obrażenia każdego pocisku.", "Шкода кожного снаряда.";
    stat_pellets: "Pellets", "弹丸数", "彈丸數", "ペレット数", "탄환 수",
        "Perdigones", "Дробины", "Projéteis", "Σκάγια",
        "Schrotkugeln", "Plombs", "Plombs", "Śruciny", "Дробини";
    stat_pellets_help: "Projectiles in each shot, for a shotgun. A shot uses one round.", "每次射击的弹丸数，用于霰弹枪。每次射击消耗一发弹药。", "每次射擊的彈丸數，用於霰彈槍。每次射擊消耗一發彈藥。", "1射ごとの弾数（ショットガン用）。1射で弾薬を1発使います。", "산탄총의 한 발당 발사체 수. 한 번 발사에 탄약 한 발을 사용합니다.",
        "Proyectiles por disparo, para una escopeta. Cada disparo gasta una munición.", "Снарядов в одном выстреле, для дробовика. Выстрел тратит один патрон.", "Projéteis por tiro, para uma espingarda. Cada tiro gasta uma munição.", "Βλήματα ανά βολή, για καραμπίνα. Κάθε βολή ξοδεύει ένα φυσίγγι.",
        "Projektile je Schuss, für Schrotflinten. Ein Schuss verbraucht eine Patrone.", "Projectiles par tir, pour un fusil à pompe. Un tir consomme une cartouche.", "Projectiles par tir, pour un fusil à pompe. Un tir consomme une cartouche.", "Pociski w jednym strzale, dla strzelby. Strzał zużywa jeden nabój.", "Снарядів за постріл, для дробовика. Постріл витрачає один набій.";
    stat_spread: "Spread", "散布", "散佈", "集弾の広がり", "확산",
        "Dispersión", "Разброс", "Dispersão", "Διασπορά",
        "Streuung", "Dispersion", "Dispersion", "Rozrzut", "Розкид";
    stat_spread_help: "The cone of a single round, in radians. Two hands: the cone on AUTO.", "单发弹的散布锥角（弧度）。双手武器：AUTO 时的锥角。", "單發彈的散佈錐角（弧度）。雙手武器：AUTO 時的錐角。", "単発時の拡散角（ラジアン）。両手持ちでは AUTO 時の角度。", "한 발의 확산 원뿔(라디안). 양손 무기: AUTO일 때의 원뿔.",
        "El cono de un solo disparo, en radianes. A dos manos: el cono en AUTO.", "Конус одиночного выстрела в радианах. Двумя руками: конус в режиме AUTO.", "O cone de um único tiro, em radianos. Duas mãos: o cone em AUTO.", "Ο κώνος μίας βολής, σε ακτίνια. Με δύο χέρια: ο κώνος στο AUTO.",
        "Streukegel eines Einzelschusses in Radiant. Zweihändig: der Kegel auf AUTO.", "Cône d'un tir isolé, en radians. À deux mains : le cône en AUTO.", "Cône d'un tir isolé, en radians. À deux mains : le cône en AUTO.", "Stożek pojedynczego strzału w radianach. Dwie ręce: stożek w trybie AUTO.", "Конус одного пострілу в радіанах. Дворучна: конус у режимі AUTO.";
    stat_speed: "Round speed", "弹速", "彈速", "弾速", "탄속",
        "Velocidad del proyectil", "Скорость снаряда", "Velocidade do projétil", "Ταχύτητα βλήματος",
        "Geschosstempo", "Vitesse du projectile", "Vitesse du projectile", "Prędkość pocisku", "Швидкість снаряда";
    stat_speed_help: "Metres a second. A round lasts 2.2 seconds, so a slow one doesn't go far.", "米/秒。子弹存在 2.2 秒，慢速弹飞不远。", "公尺/秒。子彈存在 2.2 秒，慢速彈飛不遠。", "メートル毎秒。弾は2.2秒で消えるため、遅いと遠くまで届きません。", "초당 미터. 탄환은 2.2초 동안 존재하므로 느린 탄은 멀리 가지 않습니다.",
        "Metros por segundo. Un proyectil dura 2.2 segundos, así que uno lento no llega lejos.", "Метров в секунду. Снаряд живёт 2.2 секунды, поэтому медленный далеко не улетит.", "Metros por segundo. Um projétil dura 2.2 segundos, então um lento não vai longe.", "Μέτρα ανά δευτερόλεπτο. Το βλήμα ζει 2.2 δευτερόλεπτα, οπότε ένα αργό δεν πάει μακριά.",
        "Meter pro Sekunde. Ein Geschoss lebt 2.2 Sekunden, ein langsames kommt also nicht weit.", "Mètres par seconde. Un projectile dure 2.2 secondes : lent, il ne va pas loin.", "Mètres par seconde. Un projectile dure 2.2 secondes : lent, il ne va pas loin.", "Metry na sekundę. Pocisk istnieje 2.2 sekundy, więc wolny nie leci daleko.", "Метрів за секунду. Снаряд живе 2.2 секунди, тож повільний далеко не летить.";
    stat_penetration: "Penetration", "穿透", "穿透", "貫通", "관통",
        "Penetración", "Пробитие", "Penetração", "Διάτρηση",
        "Durchschlag", "Pénétration", "Pénétration", "Penetracja", "Пробиття";
    stat_penetration_help: "Above 0 the round goes through what it hits and on to the next, until it's spent.", "大于 0 时子弹会穿过命中物并继续击中下一个目标，直到耗尽。", "大於 0 時子彈會穿過命中物並繼續擊中下一個目標，直到耗盡。", "0より大きいと弾は命中した物を貫き、力尽きるまで次の目標に向かいます。", "0보다 크면 탄환이 맞은 물체를 뚫고 다음 대상으로 계속 나아가며, 힘이 다하면 멈춥니다.",
        "Por encima de 0 el proyectil atraviesa lo que golpea y sigue al siguiente, hasta agotarse.", "При значении выше 0 снаряд пробивает цель и летит дальше к следующей, пока не иссякнет.", "Acima de 0, o projétil atravessa o que atinge e segue para o próximo, até se esgotar.", "Πάνω από 0 το βλήμα διαπερνά ό,τι χτυπά και συνεχίζει στο επόμενο, ώσπου να εξαντληθεί.",
        "Über 0 durchschlägt das Geschoss Ziele und fliegt zum nächsten, bis es verbraucht ist.", "Au-dessus de 0, le projectile traverse ce qu'il touche et continue jusqu'à épuisement.", "Au-dessus de 0, le projectile traverse ce qu'il touche et continue jusqu'à épuisement.", "Powyżej 0 pocisk przebija cel i leci dalej, aż się wyczerpie.", "Понад 0 снаряд пробиває ціль і летить далі, доки не вичерпається.";
    stat_magazine: "Magazine", "弹匣容量", "彈匣容量", "装弾数", "탄창",
        "Cargador", "Магазин", "Carregador", "Γεμιστήρας",
        "Magazin", "Chargeur", "Chargeur", "Magazynek", "Магазин";
    stat_magazine_help: "Rounds in a magazine.", "每个弹匣的弹数。", "每個彈匣的彈數。", "マガジン1本の弾数。", "탄창 하나의 탄 수.",
        "Munición por cargador.", "Патронов в магазине.", "Munição por carregador.", "Φυσίγγια ανά γεμιστήρα.",
        "Patronen pro Magazin.", "Cartouches par chargeur.", "Cartouches par chargeur.", "Naboje w magazynku.", "Набоїв у магазині.";
    stat_reload: "Reload time", "装填时间", "裝填時間", "リロード時間", "재장전 시간",
        "Tiempo de recarga", "Время перезарядки", "Tempo de recarga", "Χρόνος επαναγέμισης",
        "Nachladezeit", "Temps de rechargement", "Temps de rechargement", "Czas przeładowania", "Час перезаряджання";
    stat_reload_help: "Seconds to change a magazine.", "更换弹匣所需秒数。", "更換彈匣所需秒數。", "マガジン交換にかかる秒数。", "탄창을 교체하는 데 걸리는 초.",
        "Segundos para cambiar un cargador.", "Секунд на смену магазина.", "Segundos para trocar um carregador.", "Δευτερόλεπτα για την αλλαγή γεμιστήρα.",
        "Sekunden für den Magazinwechsel.", "Secondes pour changer de chargeur.", "Secondes pour changer de chargeur.", "Sekundy na zmianę magazynka.", "Секунд на заміну магазина.";
    stat_spares: "Spare magazines", "备用弹匣", "備用彈匣", "予備マガジン", "예비 탄창",
        "Cargadores de repuesto", "Запасные магазины", "Carregadores reserva", "Εφεδρικοί γεμιστήρες",
        "Ersatzmagazine", "Chargeurs de réserve", "Chargeurs de réserve", "Zapasowe magazynki", "Запасні магазини";
    stat_spares_help: "Spare magazines on each hip. One gun in hand uses both hips'.", "每侧腰部的备用弹匣数。单持一把枪时两侧都可使用。", "每側腰部的備用彈匣數。單持一把槍時兩側都可使用。", "左右の腰それぞれの予備数。銃を1丁だけ持つ場合は両側を使います。", "양쪽 허리 각각의 예비 탄창 수. 총을 한 자루 들면 양쪽 허리의 것을 모두 사용합니다.",
        "Cargadores de repuesto en cada cadera. Con una sola arma en mano se usan los de ambas.", "Запасные магазины на каждом бедре. С одним оружием в руках используются оба.", "Carregadores reserva em cada lado do quadril. Com uma só arma na mão, usam-se os dois lados.", "Εφεδρικοί γεμιστήρες σε κάθε γοφό. Με ένα όπλο στο χέρι χρησιμοποιούνται και των δύο.",
        "Ersatzmagazine an jeder Hüfte. Mit nur einer Waffe werden beide genutzt.", "Chargeurs de réserve sur chaque hanche. Avec une seule arme, les deux servent.", "Chargeurs de réserve sur chaque hanche. Avec une seule arme, les deux servent.", "Zapasowe magazynki na każdym biodrze. Przy jednej broni używane są oba.", "Запасні магазини на кожному стегні. З однією зброєю використовуються обидва.";
    stat_sway: "Sway", "晃动", "晃動", "照準の揺れ", "흔들림",
        "Balanceo", "Покачивание", "Oscilação", "Ταλάντευση",
        "Schwanken", "Flottement", "Flottement", "Kołysanie", "Похитування";
    stat_sway_help: "Degrees the aim wanders.", "瞄准漂移的角度。", "瞄準飄移的角度。", "照準がふらつく角度（度）。", "조준이 흔들리는 각도.",
        "Grados que se desvía la puntería.", "На сколько градусов гуляет прицел.", "Graus que a mira oscila.", "Μοίρες που περιπλανιέται η σκόπευση.",
        "Um wie viel Grad das Zielen wandert.", "Degrés dont la visée dérive.", "Degrés dont la visée dérive.", "O ile stopni błądzi celowanie.", "На скільки градусів блукає приціл.";
    stat_kick: "Kick", "后坐力", "後座力", "反動", "반동",
        "Retroceso", "Отдача", "Coice", "Ανάκρουση",
        "Rückstoß", "Recul", "Recul", "Odrzut", "Віддача";
    stat_kick_help: "How hard it kicks the view and the arm. It doesn't move your aim.", "对视角和手臂的后坐力度，不会移动瞄准点。", "對視角和手臂的後座力道，不會移動瞄準點。", "視点と腕に伝わる反動の強さ。照準は動きません。", "시점과 팔을 밀어내는 반동의 세기. 조준점은 움직이지 않습니다.",
        "Con qué fuerza sacude la vista y el brazo. No mueve tu puntería.", "Насколько сильно отдача бьёт по камере и руке. Прицел не сбивается.", "A força com que sacode a visão e o braço. Não move a sua mira.", "Πόσο δυνατά τινάζει την οθόνη και το χέρι. Δεν μετακινεί τη σκόπευση.",
        "Wie stark Sicht und Arm erschüttert werden. Verstellt nicht das Zielen.", "Force du recul sur la vue et le bras. La visée ne bouge pas.", "Force du recul sur la vue et le bras. La visée ne bouge pas.", "Jak mocno szarpie widok i rękę. Nie przesuwa celowania.", "Наскільки сильно смикає огляд і руку. Приціл не збивається.";
    stat_bloom_rounds: "Bloom rounds", "扩散发数", "擴散發數", "最大拡散までの弾数", "확산 도달 발수",
        "Disparos hasta máx. dispersión", "Выстрелов до макс. разброса", "Tiros até dispersão máxima", "Βολές έως μέγιστη διασπορά",
        "Schuss bis max. Streuung", "Tirs avant dispersion max", "Tirs avant dispersion max", "Strzały do maks. rozrzutu", "Пострілів до макс. розкиду";
    stat_bloom_rounds_help: "Rounds of held fire until the cone is at its widest.", "持续射击多少发后散布达到最大。", "持續射擊多少發後散佈達到最大。", "撃ち続けて拡散が最大になるまでの弾数。", "계속 발사했을 때 확산이 최대가 되는 발수.",
        "Disparos de fuego sostenido hasta que el cono alcanza su máximo.", "Выстрелов непрерывной стрельбы, пока конус не станет самым широким.", "Tiros de fogo contínuo até o cone atingir a largura máxima.", "Βολές συνεχούς πυρός μέχρι ο κώνος να γίνει μέγιστος.",
        "Schüsse bei Dauerfeuer, bis der Kegel am größten ist.", "Tirs en rafale continue avant que le cône soit maximal.", "Tirs en rafale continue avant que le cône soit maximal.", "Strzały ciągłego ognia, aż stożek będzie najszerszy.", "Пострілів безперервного вогню, доки конус не стане найширшим.";
    stat_bloom: "Bloom", "扩散倍率", "擴散倍率", "最大拡散の倍率", "확산 배율",
        "Multiplicador de dispersión", "Множитель разброса", "Multiplicador de dispersão", "Πολλαπλασιαστής διασποράς",
        "Streufaktor", "Facteur de dispersion", "Facteur de dispersion", "Mnożnik rozrzutu", "Множник розкиду";
    stat_bloom_help: "How wide that is: this many times the spread.", "最大散布为基础散布的多少倍。", "最大散佈為基礎散佈的多少倍。", "最大時の広がりを、基本の拡散の何倍にするか。", "최대 확산이 기본 확산의 몇 배인지.",
        "Cuánto es ese máximo: tantas veces la dispersión.", "Насколько широк этот максимум: во столько раз больше разброса.", "A largura desse máximo: tantas vezes a dispersão.", "Πόσο πλατύς είναι: τόσες φορές η διασπορά.",
        "Wie breit das ist: so oft die Streuung.", "Largeur maximale : autant de fois la dispersion.", "Largeur maximale : autant de fois la dispersion.", "Jak szeroki: tyle razy rozrzut.", "Наскільки широкий: у стільки разів більше за розкид.";

    // Dialogs, messages and errors.
    choose_sound: "Choose a sound", "选择音效", "選擇音效", "音声ファイルを選択", "사운드 선택",
        "Elegir un sonido", "Выбор звука", "Escolher um som", "Επιλογή ήχου",
        "Sound wählen", "Choisir un son", "Choisir un son", "Wybierz dźwięk", "Вибір звуку";
    sound_filter: "Sound (.ogg, .wav, .mp3)", "音频 (.ogg, .wav, .mp3)", "音訊 (.ogg, .wav, .mp3)", "音声 (.ogg, .wav, .mp3)", "사운드 (.ogg, .wav, .mp3)",
        "Sonido (.ogg, .wav, .mp3)", "Звук (.ogg, .wav, .mp3)", "Som (.ogg, .wav, .mp3)", "Ήχος (.ogg, .wav, .mp3)",
        "Sound (.ogg, .wav, .mp3)", "Son (.ogg, .wav, .mp3)", "Son (.ogg, .wav, .mp3)", "Dźwięk (.ogg, .wav, .mp3)", "Звук (.ogg, .wav, .mp3)";
    choose_pilots_dialog: "Choose the folder your pilot models are in", "选择存放驾驶员模型的文件夹", "選擇存放駕駛員模型的資料夾", "パイロットのモデルがあるフォルダーを選択", "파일럿 모델이 있는 폴더 선택",
        "Elige la carpeta donde están tus modelos de piloto", "Выберите папку с моделями пилотов", "Escolha a pasta onde estão os modelos de piloto", "Επιλέξτε τον φάκελο με τα μοντέλα πιλότων",
        "Wähle den Ordner mit deinen Pilotenmodellen", "Choisissez le dossier de vos modèles de pilotes", "Choisissez le dossier de vos modèles de pilotes", "Wybierz folder z modelami pilotów", "Виберіть теку з моделями пілотів";
    choose_game_dialog: "Choose the Never Die in Vain folder", "选择 Never Die in Vain 文件夹", "選擇 Never Die in Vain 資料夾", "Never Die in Vain のフォルダーを選択", "Never Die in Vain 폴더 선택",
        "Elige la carpeta de Never Die in Vain", "Выберите папку Never Die in Vain", "Escolha a pasta do Never Die in Vain", "Επιλέξτε τον φάκελο του Never Die in Vain",
        "Wähle den Ordner von Never Die in Vain", "Choisissez le dossier de Never Die in Vain", "Choisissez le dossier de Never Die in Vain", "Wybierz folder Never Die in Vain", "Виберіть теку Never Die in Vain";
    close_before_pilot_save: "Close the game before saving a pilot.", "保存驾驶员设置前请先关闭游戏。", "儲存駕駛員設定前請先關閉遊戲。", "パイロットの設定を保存する前にゲームを閉じてください。", "파일럿 설정을 저장하기 전에 게임을 닫으세요.",
        "Cierra el juego antes de guardar un piloto.", "Закройте игру, прежде чем сохранять пилота.", "Feche o jogo antes de salvar um piloto.", "Κλείστε το παιχνίδι πριν αποθηκεύσετε πιλότο.",
        "Schließe das Spiel, bevor du einen Piloten speicherst.", "Fermez le jeu avant d'enregistrer un pilote.", "Fermez le jeu avant d'enregistrer un pilote.", "Zamknij grę przed zapisaniem pilota.", "Закрийте гру, перш ніж зберігати пілота.";
    close_before_mod: "Close the game before changing a mod.", "修改模组前请先关闭游戏。", "修改模組前請先關閉遊戲。", "MODを変更する前にゲームを閉じてください。", "모드를 변경하기 전에 게임을 닫으세요.",
        "Cierra el juego antes de cambiar un mod.", "Закройте игру, прежде чем изменять мод.", "Feche o jogo antes de alterar um mod.", "Κλείστε το παιχνίδι πριν αλλάξετε ένα mod.",
        "Schließe das Spiel, bevor du einen Mod änderst.", "Fermez le jeu avant de modifier un mod.", "Fermez le jeu avant de modifier un mod.", "Zamknij grę przed zmianą moda.", "Закрийте гру, перш ніж змінювати мод.";
    close_before_pilots: "Close the game before switching custom pilots.", "切换自定义驾驶员前请先关闭游戏。", "切換自訂駕駛員前請先關閉遊戲。", "カスタムパイロットを切り替える前にゲームを閉じてください。", "사용자 지정 파일럿을 전환하기 전에 게임을 닫으세요.",
        "Cierra el juego antes de cambiar pilotos personalizados.", "Закройте игру, прежде чем переключать пользовательских пилотов.", "Feche o jogo antes de alternar pilotos personalizados.", "Κλείστε το παιχνίδι πριν αλλάξετε προσαρμοσμένους πιλότους.",
        "Schließe das Spiel, bevor du eigene Piloten umschaltest.", "Fermez le jeu avant de changer les pilotes personnalisés.", "Fermez le jeu avant de changer les pilotes personnalisés.", "Zamknij grę przed przełączaniem własnych pilotów.", "Закрийте гру, перш ніж перемикати власних пілотів.";
    close_before_delete: "Close the game before deleting.", "删除前请先关闭游戏。", "刪除前請先關閉遊戲。", "削除する前にゲームを閉じてください。", "삭제하기 전에 게임을 닫으세요.",
        "Cierra el juego antes de eliminar.", "Закройте игру перед удалением.", "Feche o jogo antes de excluir.", "Κλείστε το παιχνίδι πριν από τη διαγραφή.",
        "Schließe das Spiel vor dem Löschen.", "Fermez le jeu avant de supprimer.", "Fermez le jeu avant de supprimer.", "Zamknij grę przed usuwaniem.", "Закрийте гру перед видаленням.";
    read_again: "It has been read again.", "已重新读取。", "已重新讀取。", "読み直しました。", "다시 읽었습니다.",
        "Se ha vuelto a leer.", "Прочитано заново.", "Foi lido novamente.", "Διαβάστηκε ξανά.",
        "Neu eingelesen.", "Relu.", "Relu.", "Wczytano ponownie.", "Прочитано знову.";
    games_own_folder: "That is the game's own folder. Keep your models somewhere else.", "那是游戏自己的文件夹。请把模型放在别处。", "那是遊戲自己的資料夾。請把模型放在別處。", "それはゲーム自身のフォルダーです。モデルは別の場所に置いてください。", "그곳은 게임 자체의 폴더입니다. 모델은 다른 곳에 두세요.",
        "Esa es la carpeta del propio juego. Guarda tus modelos en otro sitio.", "Это папка самой игры. Храните модели в другом месте.", "Essa é a pasta do próprio jogo. Guarde seus modelos em outro lugar.", "Αυτός είναι ο φάκελος του ίδιου του παιχνιδιού. Κρατήστε τα μοντέλα αλλού.",
        "Das ist der eigene Ordner des Spiels. Bewahre deine Modelle anderswo auf.", "C'est le dossier du jeu lui-même. Rangez vos modèles ailleurs.", "C'est le dossier du jeu lui-même. Rangez vos modèles ailleurs.", "To własny folder gry. Trzymaj modele gdzie indziej.", "Це власна тека гри. Тримайте моделі в іншому місці.";
    profiles_not_read: "The mod profiles could not be read, so the mods folder was not changed.", "无法读取模组配置档，因此未改动模组文件夹。", "無法讀取模組設定檔，因此未變更模組資料夾。", "MODプロファイルを読み込めなかったため、MODフォルダーは変更していません。", "모드 프로필을 읽을 수 없어 모드 폴더를 변경하지 않았습니다.",
        "No se pudieron leer los perfiles de mods, así que la carpeta de mods no se modificó.", "Не удалось прочитать профили модов, поэтому папка модов не изменялась.", "Não foi possível ler os perfis de mods, então a pasta de mods não foi alterada.", "Δεν διαβάστηκαν τα προφίλ mod, οπότε ο φάκελος mod δεν άλλαξε.",
        "Die Mod-Profile konnten nicht gelesen werden, der Mod-Ordner blieb unverändert.", "Impossible de lire les profils de mods : le dossier des mods n'a pas été modifié.", "Impossible de lire les profils de mods : le dossier des mods n'a pas été modifié.", "Nie udało się odczytać profili modów, więc folderu modów nie zmieniono.", "Не вдалося прочитати профілі модів, тому теку модів не змінено.";
    running_no_launch: "The game is running, so the mods folder was not changed and nothing was launched. Close the game first; waiting updates are deployed when it exits.", "游戏正在运行，因此未改动模组文件夹，也未启动任何程序。请先关闭游戏；等待中的更新会在游戏退出后部署。", "遊戲執行中，因此未變更模組資料夾，也未啟動任何程式。請先關閉遊戲；等待中的更新會在遊戲結束後部署。", "ゲームが実行中のため、MODフォルダーは変更せず、何も起動していません。先にゲームを閉じてください。待機中の更新はゲーム終了後に配置されます。", "게임이 실행 중이라 모드 폴더를 변경하지 않았고 아무것도 실행하지 않았습니다. 먼저 게임을 닫으세요. 대기 중인 업데이트는 게임이 종료되면 배포됩니다.",
        "El juego está en ejecución, así que no se cambió la carpeta de mods ni se inició nada. Cierra el juego primero; las actualizaciones pendientes se instalan al salir.", "Игра запущена, поэтому папка модов не изменялась и ничего не запускалось. Сначала закройте игру; ожидающие обновления установятся после выхода.", "O jogo está em execução, então a pasta de mods não foi alterada e nada foi iniciado. Feche o jogo primeiro; atualizações pendentes são instaladas quando ele fechar.", "Το παιχνίδι εκτελείται, οπότε ο φάκελος mod δεν άλλαξε και δεν ξεκίνησε τίποτα. Κλείστε πρώτα το παιχνίδι· οι ενημερώσεις σε αναμονή εγκαθίστανται όταν κλείσει.",
        "Das Spiel läuft, daher blieb der Mod-Ordner unverändert und nichts wurde gestartet. Schließe zuerst das Spiel; wartende Updates werden beim Beenden bereitgestellt.", "Le jeu est en cours : le dossier des mods n'a pas été modifié et rien n'a été lancé. Fermez d'abord le jeu ; les mises à jour en attente seront installées à sa fermeture.", "Le jeu est en cours : le dossier des mods n'a pas été modifié et rien n'a été lancé. Fermez d'abord le jeu; les mises à jour en attente seront installées à sa fermeture.", "Gra jest uruchomiona, więc folderu modów nie zmieniono i nic nie uruchomiono. Najpierw zamknij grę; oczekujące aktualizacje zostaną zainstalowane po jej zamknięciu.", "Гру запущено, тому теку модів не змінено й нічого не запускалося. Спершу закрийте гру; оновлення в черзі встановляться після виходу.";
    game_started: "Game started.", "游戏已启动。", "遊戲已啟動。", "ゲームを起動しました。", "게임을 시작했습니다.",
        "Juego iniciado.", "Игра запущена.", "Jogo iniciado.", "Το παιχνίδι ξεκίνησε.",
        "Spiel gestartet.", "Jeu lancé.", "Jeu lancé.", "Uruchomiono grę.", "Гру запущено.";
    update_waiting: "update waiting: the game is running", "有更新等待中：游戏正在运行", "有更新等待中：遊戲執行中", "更新待機中：ゲームが実行中です", "업데이트 대기 중: 게임 실행 중",
        "actualización pendiente: el juego está en ejecución", "обновление ожидает: игра запущена", "atualização pendente: o jogo está em execução", "ενημέρωση σε αναμονή: το παιχνίδι εκτελείται",
        "Update wartet: das Spiel läuft", "mise à jour en attente : le jeu est en cours", "mise à jour en attente : le jeu est en cours", "aktualizacja czeka: gra jest uruchomiona", "оновлення очікує: гру запущено";
    link_source_not_folder: "source is not a folder", "源不是文件夹", "來源不是資料夾", "元がフォルダーではありません", "원본이 폴더가 아닙니다",
        "el origen no es una carpeta", "источник не является папкой", "a origem não é uma pasta", "η πηγή δεν είναι φάκελος",
        "Quelle ist kein Ordner", "la source n'est pas un dossier", "la source n'est pas un dossier", "źródło nie jest folderem", "джерело не є текою";
    link_source_not_file: "source is not a file", "源不是文件", "來源不是檔案", "元がファイルではありません", "원본이 파일이 아닙니다",
        "el origen no es un archivo", "источник не является файлом", "a origem não é um arquivo", "η πηγή δεν είναι αρχείο",
        "Quelle ist keine Datei", "la source n'est pas un fichier", "la source n'est pas un fichier", "źródło nie jest plikiem", "джерело не є файлом";
    link_not_junction: "not a folder or junction", "不是文件夹或目录联接", "不是資料夾或目錄連接", "フォルダーでもジャンクションでもありません", "폴더나 정션이 아닙니다",
        "no es una carpeta ni una unión", "не папка и не соединение", "não é uma pasta nem uma junção", "δεν είναι φάκελος ή junction",
        "kein Ordner und keine Junction", "ni un dossier ni une jonction", "ni un dossier ni une jonction", "to nie folder ani złącze", "не тека й не з'єднання";
    link_not_plain_file: "not a plain file", "不是普通文件", "不是一般檔案", "通常のファイルではありません", "일반 파일이 아닙니다",
        "no es un archivo normal", "не обычный файл", "não é um arquivo comum", "δεν είναι απλό αρχείο",
        "keine normale Datei", "pas un fichier ordinaire", "pas un fichier ordinaire", "to nie zwykły plik", "не звичайний файл";
    link_not_copy: "is a link, not a copy", "是链接，而不是副本", "是連結，而不是副本", "コピーではなくリンクです", "복사본이 아니라 링크입니다",
        "es un enlace, no una copia", "это ссылка, а не копия", "é um link, não uma cópia", "είναι σύνδεσμος, όχι αντίγραφο",
        "ist ein Link, keine Kopie", "est un lien, pas une copie", "est un lien, pas une copie", "to dowiązanie, nie kopia", "це посилання, а не копія";
    no_longer_ours: "no longer ours, left in place", "已不归本管理器管理，保留原处", "已不屬本管理器管理，保留原處", "管理対象ではなくなったため、そのままにしました", "더 이상 매니저 소유가 아니어서 그대로 두었습니다",
        "ya no es nuestro, se deja en su sitio", "больше не наш, оставлен на месте", "não é mais nosso, mantido no lugar", "δεν είναι πια δικό μας, έμεινε στη θέση του",
        "gehört nicht mehr uns, bleibt liegen", "ne nous appartient plus, laissé en place", "ne nous appartient plus, laissé en place", "nie należy już do nas, zostawiono", "більше не наш, залишено на місці";
    refuse_reserved: "reserved by the game", "该名称由游戏保留", "該名稱由遊戲保留", "ゲームが予約している名前です", "게임이 예약한 이름입니다",
        "reservado por el juego", "зарезервировано игрой", "reservado pelo jogo", "δεσμευμένο από το παιχνίδι",
        "vom Spiel reserviert", "réservé par le jeu", "réservé par le jeu", "zarezerwowane przez grę", "зарезервовано грою";
    refuse_name_taken: "a different entry with this name already exists in mods/", "mods/ 中已有同名的其他项目", "mods/ 中已有同名的其他項目", "mods/ に同じ名前の別の項目があります", "mods/에 같은 이름의 다른 항목이 이미 있습니다",
        "ya existe en mods/ otra entrada con este nombre", "в mods/ уже есть другой элемент с таким именем", "já existe em mods/ outra entrada com este nome", "υπάρχει ήδη άλλη καταχώριση με αυτό το όνομα στο mods/",
        "in mods/ gibt es schon einen anderen Eintrag mit diesem Namen", "une autre entrée de ce nom existe déjà dans mods/", "une autre entrée de ce nom existe déjà dans mods/", "w mods/ jest już inny element o tej nazwie", "у mods/ вже є інший елемент із такою назвою";
    refuse_replaced: "the entry in mods/ was replaced by something else", "mods/ 中的项目已被其他内容替换", "mods/ 中的項目已被其他內容取代", "mods/ 内の項目が別のものに置き換えられています", "mods/의 항목이 다른 내용으로 바뀌었습니다",
        "la entrada de mods/ fue sustituida por otra cosa", "элемент в mods/ заменён чем-то другим", "a entrada em mods/ foi substituída por outra coisa", "η καταχώριση στο mods/ αντικαταστάθηκε από κάτι άλλο",
        "der Eintrag in mods/ wurde durch etwas anderes ersetzt", "l'entrée dans mods/ a été remplacée par autre chose", "l'entrée dans mods/ a été remplacée par autre chose", "element w mods/ zastąpiono czymś innym", "елемент у mods/ замінено чимось іншим";
    refuse_appeared: "something appeared at this name in mods/", "mods/ 中该名称处出现了其他内容", "mods/ 中該名稱處出現了其他內容", "mods/ にこの名前のものが現れました", "mods/의 이 이름 위치에 다른 항목이 나타났습니다",
        "apareció algo con este nombre en mods/", "в mods/ появилось что-то с этим именем", "surgiu algo com este nome em mods/", "εμφανίστηκε κάτι με αυτό το όνομα στο mods/",
        "unter diesem Namen ist in mods/ etwas aufgetaucht", "quelque chose est apparu sous ce nom dans mods/", "quelque chose est apparu sous ce nom dans mods/", "w mods/ pod tą nazwą coś się pojawiło", "у mods/ під цією назвою щось з'явилося";
    refuse_unsafe_name: "this name would leave its folder", "此名称会超出其文件夹范围", "此名稱會超出其資料夾範圍", "この名前はフォルダーの外を指します", "이 이름은 해당 폴더를 벗어납니다",
        "este nombre se saldría de su carpeta", "это имя вывело бы за пределы папки", "este nome sairia da pasta", "αυτό το όνομα θα έβγαινε από τον φάκελό του",
        "dieser Name würde seinen Ordner verlassen", "ce nom sortirait de son dossier", "ce nom sortirait de son dossier", "ta nazwa wyszłaby poza folder", "ця назва вивела б за межі теки";
    add_zip_unsupported: "The zip is packed in a way the manager can't read. Zip it again without a password.", "这个 zip 的打包方式无法读取。请不设密码重新压缩。", "這個 zip 的封裝方式無法讀取。請不設密碼重新壓縮。", "このzipは読み込めない方式で圧縮されています。パスワードなしで圧縮し直してください。", "매니저가 읽을 수 없는 방식으로 압축된 zip입니다. 암호 없이 다시 압축하세요.",
        "El zip está comprimido de una forma que el gestor no puede leer. Vuelve a comprimirlo sin contraseña.", "Менеджер не может прочитать такой способ упаковки zip. Упакуйте заново без пароля.", "O zip foi compactado de um jeito que o gerenciador não consegue ler. Compacte novamente sem senha.", "Το zip έχει συμπιεστεί με τρόπο που ο διαχειριστής δεν διαβάζει. Συμπιέστε το ξανά χωρίς κωδικό.",
        "Die zip ist auf eine Art gepackt, die der Manager nicht lesen kann. Packe sie ohne Passwort neu.", "Le zip est compressé d'une façon que le gestionnaire ne peut pas lire. Recompressez-le sans mot de passe.", "Le zip est compressé d'une façon que le gestionnaire ne peut pas lire. Recompressez-le sans mot de passe.", "Ten zip spakowano w sposób, którego menedżer nie odczyta. Spakuj go ponownie bez hasła.", "Менеджер не може прочитати такий спосіб пакування zip. Запакуйте знову без пароля.";
    add_zip_damaged: "The zip is damaged or incomplete. Download it again.", "这个 zip 已损坏或不完整。请重新下载。", "這個 zip 已損毀或不完整。請重新下載。", "zipが壊れているか不完全です。ダウンロードし直してください。", "zip이 손상되었거나 불완전합니다. 다시 내려받으세요.",
        "El zip está dañado o incompleto. Descárgalo de nuevo.", "Zip-архив повреждён или неполный. Скачайте его заново.", "O zip está danificado ou incompleto. Baixe novamente.", "Το zip είναι κατεστραμμένο ή ελλιπές. Κατεβάστε το ξανά.",
        "Die zip ist beschädigt oder unvollständig. Lade sie erneut herunter.", "Le zip est endommagé ou incomplet. Téléchargez-le à nouveau.", "Le zip est endommagé ou incomplet. Téléchargez-le à nouveau.", "Ten zip jest uszkodzony lub niekompletny. Pobierz go ponownie.", "Zip-архів пошкоджений або неповний. Завантажте його знову.";
    add_manifest_damaged: "Its mod.json is damaged or incomplete.", "它的 mod.json 已损坏或不完整。", "它的 mod.json 已損毀或不完整。", "mod.json が壊れているか不完全です。", "mod.json이 손상되었거나 불완전합니다.",
        "Su mod.json está dañado o incompleto.", "Его mod.json повреждён или неполный.", "O mod.json dele está danificado ou incompleto.", "Το mod.json του είναι κατεστραμμένο ή ελλιπές.",
        "Seine mod.json ist beschädigt oder unvollständig.", "Son mod.json est endommagé ou incomplet.", "Son mod.json est endommagé ou incomplet.", "Jego mod.json jest uszkodzony lub niekompletny.", "Його mod.json пошкоджений або неповний.";
    add_denied: "Windows did not let the manager read or copy it. Close any program using it and try again.", "Windows 不允许管理器读取或复制它。请关闭正在使用它的程序后重试。", "Windows 不允許管理器讀取或複製它。請關閉正在使用它的程式後再試一次。", "Windows が読み取りやコピーを許可しませんでした。使用中のプログラムを閉じて、もう一度お試しください。", "Windows가 읽기 또는 복사를 허용하지 않았습니다. 사용 중인 프로그램을 닫고 다시 시도하세요.",
        "Windows no permitió que el gestor lo leyera o copiara. Cierra el programa que lo esté usando e inténtalo de nuevo.", "Windows не дал менеджеру прочитать или скопировать его. Закройте программу, которая его использует, и повторите.", "O Windows não deixou o gerenciador ler ou copiar. Feche o programa que está usando e tente novamente.", "Τα Windows δεν επέτρεψαν στον διαχειριστή να το διαβάσει ή να το αντιγράψει. Κλείστε το πρόγραμμα που το χρησιμοποιεί και δοκιμάστε ξανά.",
        "Windows hat dem Manager das Lesen oder Kopieren nicht erlaubt. Schließe das Programm, das es verwendet, und versuche es erneut.", "Windows a empêché le gestionnaire de le lire ou de le copier. Fermez le programme qui l'utilise et réessayez.", "Windows a empêché le gestionnaire de le lire ou de le copier. Fermez le programme qui l'utilise et réessayez.", "Windows nie pozwolił menedżerowi go odczytać ani skopiować. Zamknij program, który go używa, i spróbuj ponownie.", "Windows не дав менеджеру прочитати або скопіювати його. Закрийте програму, яка його використовує, і спробуйте знову.";
    add_disk_full: "The disk is full.", "磁盘已满。", "磁碟已滿。", "ディスクがいっぱいです。", "디스크가 가득 찼습니다.",
        "El disco está lleno.", "Диск заполнен.", "O disco está cheio.", "Ο δίσκος είναι γεμάτος.",
        "Der Datenträger ist voll.", "Le disque est plein.", "Le disque est plein.", "Dysk jest pełny.", "Диск заповнений.";
    add_copy_failed: "It could not be read or copied.", "无法读取或复制它。", "無法讀取或複製它。", "読み取りまたはコピーができませんでした。", "읽거나 복사할 수 없었습니다.",
        "No se pudo leer ni copiar.", "Его не удалось прочитать или скопировать.", "Não foi possível ler nem copiar.", "Δεν ήταν δυνατή η ανάγνωση ή η αντιγραφή του.",
        "Es konnte nicht gelesen oder kopiert werden.", "Impossible de le lire ou de le copier.", "Impossible de le lire ou de le copier.", "Nie udało się go odczytać ani skopiować.", "Його не вдалося прочитати або скопіювати.";
    no_mod_json_folder: "no mod.json in the folder", "文件夹中没有 mod.json", "資料夾中沒有 mod.json", "フォルダーに mod.json がありません", "폴더에 mod.json이 없습니다",
        "no hay mod.json en la carpeta", "в папке нет mod.json", "não há mod.json na pasta", "δεν υπάρχει mod.json στον φάκελο",
        "keine mod.json im Ordner", "aucun mod.json dans le dossier", "aucun mod.json dans le dossier", "brak mod.json w folderze", "у теці немає mod.json";
    expected_zip: "expected a .zip or a folder", "需要 .zip 或文件夹", "需要 .zip 或資料夾", ".zip かフォルダーが必要です", ".zip 또는 폴더가 필요합니다",
        "se esperaba un .zip o una carpeta", "ожидался .zip или папка", "era esperado um .zip ou uma pasta", "αναμενόταν .zip ή φάκελος",
        "eine .zip oder ein Ordner erwartet", "un .zip ou un dossier est attendu", "un .zip ou un dossier est attendu", "oczekiwano .zip lub folderu", "очікувався .zip або тека";
    no_mod_json_zip: "no mod.json at the zip's root", "zip 根目录中没有 mod.json", "zip 根目錄中沒有 mod.json", "zipの直下に mod.json がありません", "zip 루트에 mod.json이 없습니다",
        "no hay mod.json en la raíz del zip", "в корне zip нет mod.json", "não há mod.json na raiz do zip", "δεν υπάρχει mod.json στη ρίζα του zip",
        "keine mod.json im Wurzelverzeichnis der zip", "aucun mod.json à la racine du zip", "aucun mod.json à la racine du zip", "brak mod.json w katalogu głównym zipa", "у корені zip немає mod.json";
    not_in_the_mods_folder: "not in the mods folder", "不在模组文件夹中", "不在模組資料夾中", "MODフォルダー内にありません", "모드 폴더에 없습니다",
        "no está en la carpeta de mods", "нет в папке модов", "não está na pasta de mods", "δεν είναι στον φάκελο mod",
        "nicht im Mod-Ordner", "absent du dossier des mods", "absent du dossier des mods", "nie ma w folderze modów", "немає в теці модів";
    mod_name_empty: "name is empty", "名称为空", "名稱為空", "名前が空です", "이름이 비어 있습니다",
        "el nombre está vacío", "имя пустое", "o nome está vazio", "το όνομα είναι κενό",
        "Name ist leer", "le nom est vide", "le nom est vide", "nazwa jest pusta", "назва порожня";
    not_json_object: "the file is not a JSON object", "文件不是 JSON 对象", "檔案不是 JSON 物件", "ファイルがJSONオブジェクトではありません", "파일이 JSON 객체가 아닙니다",
        "el archivo no es un objeto JSON", "файл не является объектом JSON", "o arquivo não é um objeto JSON", "το αρχείο δεν είναι αντικείμενο JSON",
        "die Datei ist kein JSON-Objekt", "le fichier n'est pas un objet JSON", "le fichier n'est pas un objet JSON", "plik nie jest obiektem JSON", "файл не є об'єктом JSON";
    not_sound_type: "it is not an .ogg, .wav or .mp3 file", "它不是 .ogg、.wav 或 .mp3 文件", "它不是 .ogg、.wav 或 .mp3 檔案", ".ogg、.wav、.mp3 のいずれでもありません", ".ogg, .wav 또는 .mp3 파일이 아닙니다",
        "no es un archivo .ogg, .wav ni .mp3", "это не файл .ogg, .wav или .mp3", "não é um arquivo .ogg, .wav ou .mp3", "δεν είναι αρχείο .ogg, .wav ή .mp3",
        "keine .ogg-, .wav- oder .mp3-Datei", "ce n'est pas un fichier .ogg, .wav ou .mp3", "ce n'est pas un fichier .ogg, .wav ou .mp3", "to nie plik .ogg, .wav ani .mp3", "це не файл .ogg, .wav чи .mp3";
    damaged_audio: "it is damaged, or not audio at all", "文件已损坏或根本不是音频", "檔案已損毀或根本不是音訊", "壊れているか、音声ファイルではありません", "손상되었거나 오디오가 아닙니다",
        "está dañado o no es audio", "файл повреждён или это вообще не аудио", "está danificado ou nem é áudio", "είναι κατεστραμμένο ή δεν είναι ήχος",
        "beschädigt oder gar kein Audio", "endommagé, ou pas du tout de l'audio", "endommagé, ou pas du tout de l'audio", "uszkodzony albo to w ogóle nie dźwięk", "пошкоджений або взагалі не аудіо";
    sound_too_long: "the sound is too long to decode", "音频过长，无法解码", "音訊過長，無法解碼", "音声が長すぎてデコードできません", "오디오가 너무 길어 디코딩할 수 없습니다",
        "el sonido es demasiado largo para decodificarlo", "звук слишком длинный для декодирования", "o som é longo demais para decodificar", "ο ήχος είναι πολύ μεγάλος για αποκωδικοποίηση",
        "der Sound ist zu lang zum Dekodieren", "le son est trop long à décoder", "le son est trop long à décoder", "dźwięk jest za długi do zdekodowania", "звук задовгий для декодування";
    no_audio: "no audio in it", "其中没有音频", "其中沒有音訊", "音声が入っていません", "오디오가 들어 있지 않습니다",
        "no contiene audio", "в нём нет звука", "não há áudio nele", "δεν περιέχει ήχο",
        "enthält kein Audio", "aucun son dedans", "aucun son dedans", "brak dźwięku", "у ньому немає звуку";
    bad_codec: "the game can't play its codec (an .ogg must be Vorbis, not Opus)", "游戏无法播放其编码（.ogg 必须是 Vorbis，不能是 Opus）", "遊戲無法播放其編碼（.ogg 必須是 Vorbis，不能是 Opus）", "ゲームが再生できないコーデックです（.ogg は Opus ではなく Vorbis にしてください）", "게임이 이 코덱을 재생할 수 없습니다(.ogg는 Opus가 아닌 Vorbis여야 함)",
        "el juego no puede reproducir su códec (un .ogg debe ser Vorbis, no Opus)", "игра не воспроизводит этот кодек (.ogg должен быть Vorbis, а не Opus)", "o jogo não toca esse codec (um .ogg precisa ser Vorbis, não Opus)", "το παιχνίδι δεν παίζει αυτόν τον κωδικοποιητή (το .ogg πρέπει να είναι Vorbis, όχι Opus)",
        "das Spiel kann den Codec nicht abspielen (.ogg muss Vorbis sein, nicht Opus)", "le jeu ne peut pas lire son codec (un .ogg doit être en Vorbis, pas en Opus)", "le jeu ne peut pas lire son codec (un .ogg doit être en Vorbis, pas en Opus)", "gra nie odtworzy tego kodeka (.ogg musi być Vorbis, nie Opus)", "гра не відтворює цей кодек (.ogg має бути Vorbis, а не Opus)";
    game_not_found: "NDIV game folder not found", "未找到 NDIV 游戏文件夹", "找不到 NDIV 遊戲資料夾", "NDIV のゲームフォルダーが見つかりません", "NDIV 게임 폴더를 찾을 수 없습니다",
        "No se encontró la carpeta del juego NDIV", "Папка игры NDIV не найдена", "Pasta do jogo NDIV não encontrada", "Ο φάκελος του παιχνιδιού NDIV δεν βρέθηκε",
        "NDIV-Spielordner nicht gefunden", "Dossier du jeu NDIV introuvable", "Dossier du jeu NDIV introuvable", "Nie znaleziono folderu gry NDIV", "Теку гри NDIV не знайдено";

    // Contact sheets: window, queue and poster.
    contact_sheet: "Contact sheet", "联系表", "聯絡表", "コンタクトシート", "콘택트 시트",
        "Hoja de contactos", "Контактный лист", "Folha de contato", "Φύλλο επαφών",
        "Kontaktbogen", "Planche-contact", "Planche-contact", "Arkusz poglądowy", "Контактний аркуш";
    generate_contact_sheet: "Generate contact sheet", "生成联系表", "產生聯絡表", "コンタクトシートを生成", "콘택트 시트 생성",
        "Generar hoja de contactos", "Создать контактный лист", "Gerar folha de contato", "Δημιουργία φύλλου επαφών",
        "Kontaktbogen erstellen", "Créer une planche-contact", "Créer une planche-contact", "Utwórz arkusz poglądowy", "Створити контактний аркуш";
    generate_contact_sheet_hover: "Generate a 360° contact sheet of the model in its rest pose, then preview it before saving", "生成模型静止姿势的 360° 联系表，并在保存前预览", "產生模型靜止姿勢的 360° 聯絡表，並在儲存前預覽", "モデルをレストポーズのまま 360° コンタクトシートにし、保存前にプレビューします", "모델의 정지 자세를 360° 콘택트 시트로 생성하고 저장 전에 미리 봅니다",
        "Generar una hoja de contactos de 360° del modelo en reposo y previsualizarla antes de guardar", "Создать контактный лист 360° модели в исходной позе и посмотреть его перед сохранением", "Gerar uma folha de contato 360° do modelo na pose de repouso e pré-visualizar antes de salvar", "Δημιουργία φύλλου επαφών 360° του μοντέλου στη στάση ηρεμίας, με προεπισκόπηση πριν την αποθήκευση",
        "Einen 360°-Kontaktbogen des Modells in Ruhepose erzeugen und vor dem Speichern ansehen", "Créer une planche-contact à 360° du modèle au repos et la prévisualiser avant de l'enregistrer", "Créer une planche-contact à 360° du modèle au repos et la prévisualiser avant de l'enregistrer", "Utwórz arkusz 360° modelu w pozie spoczynkowej i obejrzyj go przed zapisaniem", "Створити аркуш 360° моделі в позі спокою й переглянути перед збереженням";
    sheet_save_jpg: "Save JPG…", "保存 JPG…", "儲存 JPG…", "JPG を保存…", "JPG 저장…",
        "Guardar JPG…", "Сохранить JPG…", "Salvar JPG…", "Αποθήκευση JPG…",
        "JPG speichern…", "Enregistrer en JPG…", "Enregistrer en JPG…", "Zapisz JPG…", "Зберегти JPG…";
    sheet_queue: "QUEUE", "队列", "佇列", "キュー", "대기열",
        "COLA", "ОЧЕРЕДЬ", "FILA", "ΟΥΡΑ",
        "WARTESCHLANGE", "FILE D'ATTENTE", "FILE D'ATTENTE", "KOLEJKA", "ЧЕРГА";
    sheet_no_sheet: "No contact sheet yet.", "还没有联系表。", "還沒有聯絡表。", "コンタクトシートはまだありません。", "아직 콘택트 시트가 없습니다.",
        "Todavía no hay hoja de contactos.", "Контактного листа пока нет.", "Ainda não há folha de contato.", "Δεν υπάρχει φύλλο επαφών ακόμη.",
        "Noch kein Kontaktbogen.", "Aucune planche-contact pour l'instant.", "Aucune planche-contact pour l'instant.", "Nie ma jeszcze arkusza.", "Контактного аркуша ще немає.";
    sheet_no_sheet_hint: "Right-click a pilot or a Mod Editor item, then choose Generate contact sheet to preview it.", "右键点击驾驶员或模组编辑器中的物品，然后选择“生成联系表”进行预览。", "右鍵點擊駕駛員或模組編輯器中的物品，然後選擇「產生聯絡表」進行預覽。", "パイロットまたはMODエディターのアイテムを右クリックして「コンタクトシートを生成」を選ぶとプレビューできます。", "파일럿이나 모드 편집기 항목을 오른쪽 클릭한 다음 '콘택트 시트 생성'을 선택해 미리 보세요.",
        "Haz clic derecho en un piloto o en un elemento del Editor de mods y elige Generar hoja de contactos.", "Щёлкните правой кнопкой пилота или предмет в редакторе модов и выберите «Создать контактный лист».", "Clique com o botão direito em um piloto ou item do Editor de mods e escolha Gerar folha de contato.", "Κάντε δεξί κλικ σε πιλότο ή στοιχείο του Επεξεργαστή mod και επιλέξτε Δημιουργία φύλλου επαφών.",
        "Klicke einen Piloten oder einen Eintrag im Mod-Editor mit rechts an und wähle „Kontaktbogen erstellen“.", "Faites un clic droit sur un pilote ou un objet de l'éditeur, puis choisissez Créer une planche-contact.", "Faites un clic droit sur un pilote ou un objet de l'éditeur, puis choisissez Créer une planche-contact.", "Kliknij prawym pilota lub przedmiot w edytorze modów i wybierz „Utwórz arkusz poglądowy”.", "Клацніть правою кнопкою пілота або предмет у редакторі й виберіть «Створити контактний аркуш».";
    sheet_queue_empty: "Nothing is queued.", "队列中没有项目。", "佇列中沒有項目。", "キューは空です。", "대기열이 비어 있습니다.",
        "No hay nada en la cola.", "Очередь пуста.", "Nada na fila.", "Η ουρά είναι άδεια.",
        "Nichts in der Warteschlange.", "La file est vide.", "La file est vide.", "Kolejka jest pusta.", "Черга порожня.";
    sheet_clear_finished: "Clear finished", "清除已完成", "清除已完成", "完了分を消去", "완료된 항목 지우기",
        "Limpiar terminados", "Убрать готовые", "Limpar concluídos", "Εκκαθάριση ολοκληρωμένων",
        "Fertige entfernen", "Effacer les terminés", "Effacer les terminés", "Usuń ukończone", "Прибрати готові";
    sheet_remove: "Remove", "移除", "移除", "削除", "제거",
        "Quitar", "Убрать", "Remover", "Αφαίρεση",
        "Entfernen", "Retirer", "Retirer", "Usuń", "Прибрати";
    sheet_retry: "Retry", "重试", "重試", "再試行", "다시 시도",
        "Reintentar", "Повторить", "Tentar de novo", "Επανάληψη",
        "Erneut versuchen", "Réessayer", "Réessayer", "Ponów", "Повторити";
    sheet_cancel: "Cancel", "取消", "取消", "キャンセル", "취소",
        "Cancelar", "Отмена", "Cancelar", "Άκυρο",
        "Abbrechen", "Annuler", "Annuler", "Anuluj", "Скасувати";
    sheet_cancelled: "Cancelled", "已取消", "已取消", "キャンセル済み", "취소됨",
        "Cancelado", "Отменено", "Cancelado", "Ακυρώθηκε",
        "Abgebrochen", "Annulé", "Annulé", "Anulowano", "Скасовано";
    sheet_finished: "Ready", "已完成", "已完成", "完了", "완료됨",
        "Lista", "Готово", "Pronta", "Έτοιμο",
        "Fertig", "Prête", "Prête", "Gotowy", "Готово";
    sheet_queued: "Queued", "排队中", "排隊中", "待機中", "대기 중",
        "En cola", "В очереди", "Na fila", "Στην ουρά",
        "Eingereiht", "En file", "En file", "W kolejce", "У черзі";
    sheet_loading_model: "Loading the model…", "正在加载模型…", "正在載入模型…", "モデルを読み込み中…", "모델을 불러오는 중…",
        "Cargando el modelo…", "Загрузка модели…", "Carregando o modelo…", "Φόρτωση μοντέλου…",
        "Modell wird geladen…", "Chargement du modèle…", "Chargement du modèle…", "Wczytywanie modelu…", "Завантаження моделі…";
    sheet_compositing: "Laying out the sheet…", "正在排版…", "正在排版…", "シートをレイアウト中…", "시트를 배치하는 중…",
        "Maquetando la hoja…", "Компоновка листа…", "Montando a folha…", "Σύνθεση φύλλου…",
        "Bogen wird gesetzt…", "Mise en page de la planche…", "Mise en page de la planche…", "Składanie arkusza…", "Компонування аркуша…";
    sheet_cancelling: "Cancelling…", "正在取消…", "正在取消…", "キャンセル中…", "취소하는 중…",
        "Cancelando…", "Отмена…", "Cancelando…", "Ακύρωση…",
        "Wird abgebrochen…", "Annulation…", "Annulation…", "Anulowanie…", "Скасування…";
    sheet_library_empty: "the animation library has no clips", "动画库中没有片段", "動畫庫中沒有片段", "アニメーションライブラリにクリップがありません", "애니메이션 라이브러리에 클립이 없습니다",
        "la biblioteca de animaciones no tiene clips", "в библиотеке анимаций нет клипов", "a biblioteca de animações não tem clipes", "η βιβλιοθήκη κινήσεων δεν έχει κλιπ",
        "die Animationsbibliothek hat keine Clips", "la bibliothèque d'animations est vide", "la bibliothèque d'animations est vide", "biblioteka animacji nie ma klipów", "у бібліотеці анімацій немає кліпів";
    sheet_incompatible: "this pilot is not skinned to the shared pilot skeleton, so in-game clips cannot be applied", "此驾驶员未绑定到共用的驾驶员骨架，因此无法应用游戏内片段", "此駕駛員未綁定到共用的駕駛員骨架，因此無法套用遊戲內片段", "このパイロットは共通のパイロットスケルトンに割り当てられていないため、ゲーム内クリップを適用できません", "이 파일럿은 공용 파일럿 스켈레톤에 스키닝되지 않아 게임 내 클립을 적용할 수 없습니다",
        "este piloto no está vinculado al esqueleto compartido de pilotos, así que no se pueden aplicar los clips del juego", "этот пилот не привязан к общему скелету пилотов, поэтому игровые клипы применить нельзя", "este piloto não está ligado ao esqueleto compartilhado de pilotos, então os clipes do jogo não podem ser aplicados", "αυτός ο πιλότος δεν είναι δεμένος στον κοινό σκελετό πιλότων, οπότε τα κλιπ του παιχνιδιού δεν εφαρμόζονται",
        "dieser Pilot ist nicht an das gemeinsame Pilotenskelett gebunden, Spielclips sind daher nicht anwendbar", "ce pilote n'est pas lié au squelette commun des pilotes : les animations du jeu ne peuvent pas être appliquées", "ce pilote n'est pas lié au squelette commun des pilotes : les animations du jeu ne peuvent pas être appliquées", "ten pilot nie jest podpięty do wspólnego szkieletu, więc nie można użyć klipów z gry", "цей пілот не прив'язаний до спільного скелета, тому ігрові кліпи застосувати не можна";
    sheet_missing_clip: "this model no longer has that animation clip", "此模型已没有该动画片段", "此模型已沒有該動畫片段", "このモデルにはそのアニメーションクリップがありません", "이 모델에 더 이상 그 애니메이션 클립이 없습니다",
        "este modelo ya no tiene ese clip de animación", "в этой модели больше нет этого клипа анимации", "este modelo não tem mais esse clipe de animação", "αυτό το μοντέλο δεν έχει πια αυτό το κλιπ κίνησης",
        "dieses Modell hat den Animationsclip nicht mehr", "ce modèle n'a plus ce clip d'animation", "ce modèle n'a plus ce clip d'animation", "ten model nie ma już tego klipu animacji", "у моделі більше немає цього кліпу анімації";
    sheet_export_title: "Save contact sheet as JPG", "保存联系表为 JPG", "儲存聯絡表為 JPG", "コンタクトシートを JPG として保存", "콘택트 시트를 JPG로 저장",
        "Guardar hoja de contactos como JPG", "Сохранить контактный лист как JPG", "Salvar folha de contato como JPG", "Αποθήκευση φύλλου επαφών ως JPG",
        "Kontaktbogen als JPG speichern", "Enregistrer la planche-contact en JPG", "Enregistrer la planche-contact en JPG", "Zapisz arkusz jako JPG", "Зберегти контактний аркуш як JPG";
    sheet_no_gpu: "The graphics device is unavailable, so contact sheets cannot be generated right now.", "图形设备不可用，目前无法生成联系表。", "圖形裝置無法使用，目前無法產生聯絡表。", "グラフィックデバイスを利用できないため、現在はコンタクトシートを作成できません。", "그래픽 장치를 사용할 수 없어 지금은 콘택트 시트를 생성할 수 없습니다.",
        "El dispositivo gráfico no está disponible, así que ahora no se pueden generar hojas de contactos.", "Графическое устройство недоступно, поэтому сейчас нельзя создавать контактные листы.", "O dispositivo gráfico está indisponível, então não é possível gerar folhas de contato agora.", "Η συσκευή γραφικών δεν είναι διαθέσιμη, οπότε δεν μπορούν να δημιουργηθούν φύλλα επαφών τώρα.",
        "Das Grafikgerät ist nicht verfügbar, derzeit können keine Kontaktbögen erstellt werden.", "Le périphérique graphique est indisponible : impossible de créer des planches-contacts.", "Le périphérique graphique est indisponible : impossible de créer des planches-contacts.", "Urządzenie graficzne jest niedostępne, więc nie można teraz tworzyć arkuszy.", "Графічний пристрій недоступний, тому зараз не можна створювати контактні аркуші.";
    sheet_worker_stopped: "The contact sheet worker stopped unexpectedly.", "联系表生成线程意外停止。", "聯絡表產生執行緒意外停止。", "コンタクトシートの処理が予期せず停止しました。", "콘택트 시트 작업이 예기치 않게 중지되었습니다.",
        "El proceso de la hoja de contactos se detuvo inesperadamente.", "Процесс создания контактных листов неожиданно остановился.", "O processo da folha de contato parou inesperadamente.", "Η διεργασία φύλλου επαφών σταμάτησε απροσδόκητα.",
        "Die Kontaktbogen-Erstellung wurde unerwartet beendet.", "La création de planches-contacts s'est arrêtée de façon inattendue.", "La création de planches-contacts s'est arrêtée de façon inattendue.", "Proces tworzenia arkuszy zatrzymał się niespodziewanie.", "Процес створення аркушів несподівано зупинився.";
    sheet_stale: "The model changed since this sheet was made. Generate it again, then save it to update the file.", "生成此联系表后模型已更改。请重新生成并保存以更新文件。", "產生此聯絡表後模型已變更。請重新產生並儲存以更新檔案。", "このシートを作成した後にモデルが変更されました。もう一度作成して保存すると更新されます。", "이 시트를 만든 뒤 모델이 변경되었습니다. 다시 생성한 다음 저장해 파일을 업데이트하세요.",
        "El modelo cambió desde que se hizo esta hoja. Genérala de nuevo y guárdala para actualizar el archivo.", "Модель изменилась после создания листа. Создайте его заново и сохраните, чтобы обновить файл.", "O modelo mudou desde que a folha foi feita. Gere-a novamente e salve para atualizar o arquivo.", "Το μοντέλο άλλαξε από τότε που φτιάχτηκε το φύλλο. Δημιουργήστε το ξανά και αποθηκεύστε για ενημέρωση του αρχείου.",
        "Das Modell wurde seit diesem Bogen geändert. Erstelle ihn neu und speichere, um die Datei zu aktualisieren.", "Le modèle a changé depuis la création de cette planche. Recréez-la, puis enregistrez pour mettre le fichier à jour.", "Le modèle a changé depuis la création de cette planche. Recréez-la, puis enregistrez pour mettre le fichier à jour.", "Model zmienił się od utworzenia arkusza. Utwórz go ponownie i zapisz, aby zaktualizować plik.", "Модель змінилася після створення аркуша. Створіть його знову та збережіть, щоб оновити файл.";
    sheet_kicker: "CONTACT SHEET", "模型联系表", "模型聯絡表", "コンタクトシート", "콘택트 시트",
        "HOJA DE CONTACTOS", "КОНТАКТНЫЙ ЛИСТ", "FOLHA DE CONTATO", "ΦΥΛΛΟ ΕΠΑΦΩΝ",
        "KONTAKTBOGEN", "PLANCHE-CONTACT", "PLANCHE-CONTACT", "ARKUSZ POGLĄDOWY", "КОНТАКТНИЙ АРКУШ";
    sheet_triangles: "Triangles", "三角形", "三角形", "三角形", "삼각형",
        "Triángulos", "Треугольники", "Triângulos", "Τρίγωνα",
        "Dreiecke", "Triangles", "Triangles", "Trójkąty", "Трикутники";
    sheet_materials: "Materials", "材质", "材質", "マテリアル", "재질",
        "Materiales", "Материалы", "Materiais", "Υλικά",
        "Materialien", "Matériaux", "Matériaux", "Materiały", "Матеріали";
    sheet_textures: "Textures", "贴图", "貼圖", "テクスチャ", "텍스처",
        "Texturas", "Текстуры", "Texturas", "Υφές",
        "Texturen", "Textures", "Textures", "Tekstury", "Текстури";
    sheet_rendered: "rendered", "渲染面数", "渲染面數", "描画ポリゴン", "렌더링됨",
        "renderizados", "отрисовано", "renderizados", "αποδοθέντα",
        "gerendert", "affichés", "affichés", "renderowane", "відмальовано";
    sheet_draw_calls: "Draw calls", "绘制调用", "繪製呼叫", "ドローコール", "드로우 콜",
        "Llamadas de dibujo", "Вызовы отрисовки", "Chamadas de desenho", "Κλήσεις σχεδίασης",
        "Draw Calls", "Appels de rendu", "Appels de rendu", "Wywołania rysowania", "Виклики малювання";
    sheet_draw_calls_note: "one per mesh part, before batching", "每个网格部件一次，未合批", "每個網格部件一次，未合批", "メッシュパーツごとに1回（バッチ処理前）", "메시 파트당 1회, 배칭 전",
        "una por parte de malla, antes del batching", "по одному на часть меша, до батчинга", "uma por parte da malha, antes do batching", "μία ανά τμήμα πλέγματος, πριν το batching",
        "eins pro Meshteil, vor dem Batching", "un par partie de maillage, avant regroupement", "un par partie de maillage, avant regroupement", "po jednym na część siatki, przed batchingiem", "по одному на частину меша, до батчингу";
    sheet_vram: "Estimated VRAM usage", "预计显存占用", "預估顯示記憶體用量", "推定VRAM使用量", "예상 VRAM 사용량",
        "Uso estimado de VRAM", "Расчётный расход VRAM", "Uso estimado de VRAM", "Εκτιμώμενη χρήση VRAM",
        "Geschätzter VRAM-Bedarf", "Mémoire vidéo estimée", "Mémoire vidéo estimée", "Szacowane zużycie VRAM", "Орієнтовне використання VRAM";
    sheet_vram_note: "uncompressed; in-game use may differ", "按未压缩计算，游戏内实际占用可能不同", "以未壓縮計算，遊戲內實際用量可能不同", "非圧縮での試算。ゲーム内では異なる場合あり", "비압축 기준, 게임 내 실제 사용량은 다를 수 있음",
        "sin comprimir; en el juego puede variar", "без сжатия; в игре может отличаться", "sem compressão; no jogo pode variar", "χωρίς συμπίεση· στο παιχνίδι μπορεί να διαφέρει",
        "unkomprimiert; im Spiel evtl. anders", "non compressé ; peut différer en jeu", "non compressé; peut différer en jeu", "bez kompresji; w grze może być inaczej", "без стиснення; у грі може відрізнятися";
    sheet_images: "images in the file", "文件内的图像", "檔案內的影像", "ファイル内の画像", "파일에 포함된 이미지",
        "imágenes en el archivo", "изображения в файле", "imagens no arquivo", "εικόνες στο αρχείο",
        "Bilder in der Datei", "images dans le fichier", "images dans le fichier", "obrazy w pliku", "зображення у файлі";
    sheet_generated_by: "Generated by NDIV Mod Manager", "由 NDIV Mod Manager 生成", "由 NDIV Mod Manager 產生", "NDIV Mod Manager で作成", "NDIV Mod Manager로 생성",
        "Generado con NDIV Mod Manager", "Создано в NDIV Mod Manager", "Gerado pelo NDIV Mod Manager", "Δημιουργήθηκε με το NDIV Mod Manager",
        "Erstellt mit NDIV Mod Manager", "Créé par NDIV Mod Manager", "Créé par NDIV Mod Manager", "Utworzono w NDIV Mod Manager", "Створено в NDIV Mod Manager";

    // Replacing a texture or a sound.
    replace_menu: "Replace a texture or sound", "替换贴图或声音", "取代貼圖或聲音", "テクスチャやサウンドを差し替え", "텍스처 또는 사운드 교체",
        "Reemplazar una textura o sonido", "Заменить текстуру или звук", "Substituir uma textura ou som", "Αντικατάσταση υφής ή ήχου",
        "Textur oder Sound ersetzen", "Remplacer une texture ou un son", "Remplacer une texture ou un son", "Podmień teksturę lub dźwięk", "Замінити текстуру або звук";
    replacements: "Replacements", "替换文件", "取代檔案", "差し替え", "교체 파일",
        "Reemplazos", "Замены", "Substituições", "Αντικαταστάσεις",
        "Ersetzungen", "Remplacements", "Remplacements", "Podmiany", "Заміни";
    replace_filter: "Filter the game's files", "筛选游戏文件", "篩選遊戲檔案", "ゲームのファイルを絞り込み", "게임 파일 필터",
        "Filtrar los archivos del juego", "Фильтр файлов игры", "Filtrar os arquivos do jogo", "Φίλτρο αρχείων του παιχνιδιού",
        "Spieldateien filtern", "Filtrer les fichiers du jeu", "Filtrer les fichiers du jeu", "Filtruj pliki gry", "Фільтр файлів гри";
    replace_no_list: "The game has not written its list of files yet. Start it once with this command, then open this again:", "游戏尚未写出文件列表。请用以下命令启动一次游戏，然后重新打开此窗口：", "遊戲尚未寫出檔案清單。請用以下指令啟動一次遊戲，然後重新開啟此視窗：", "ゲームがまだファイル一覧を書き出していません。次のコマンドで一度起動してから、もう一度開いてください：", "게임이 아직 파일 목록을 만들지 않았습니다. 다음 명령으로 한 번 실행한 뒤 다시 여세요:",
        "El juego aún no ha escrito su lista de archivos. Ábrelo una vez con este comando y vuelve a abrir esto:", "Игра ещё не записала список своих файлов. Запустите её один раз с этой командой и откройте это окно снова:", "O jogo ainda não gravou a lista de arquivos. Inicie-o uma vez com este comando e abra isto de novo:", "Το παιχνίδι δεν έχει γράψει ακόμη τη λίστα των αρχείων του. Ξεκινήστε το μία φορά με αυτή την εντολή και ανοίξτε το ξανά:",
        "Das Spiel hat seine Dateiliste noch nicht geschrieben. Starte es einmal mit diesem Befehl und öffne dies erneut:", "Le jeu n'a pas encore écrit sa liste de fichiers. Lancez-le une fois avec cette commande, puis rouvrez ceci :", "Le jeu n'a pas encore écrit sa liste de fichiers. Lancez-le une fois avec cette commande, puis rouvrez ceci :", "Gra nie zapisała jeszcze listy swoich plików. Uruchom ją raz z tym poleceniem i otwórz to ponownie:", "Гра ще не записала список своїх файлів. Запустіть її один раз із цією командою й відкрийте це знову:";
    not_replaceable: "the game can't take a plain file there", "游戏无法在该路径使用普通文件", "遊戲無法在該路徑使用一般檔案", "その場所には通常のファイルを使えません", "해당 경로에는 일반 파일을 쓸 수 없습니다",
        "el juego no admite ahí un archivo suelto", "игра не может принять там обычный файл", "o jogo não aceita um arquivo comum ali", "το παιχνίδι δεν δέχεται εκεί απλό αρχείο",
        "das Spiel kann dort keine einfache Datei annehmen", "le jeu ne peut pas prendre un simple fichier à cet endroit", "le jeu ne peut pas prendre un simple fichier à cet endroit", "gra nie przyjmie tam zwykłego pliku", "гра не може взяти там звичайний файл";
    damaged_picture: "the picture is damaged", "图片已损坏", "圖片已損毀", "画像が壊れています", "그림이 손상되었습니다",
        "la imagen está dañada", "изображение повреждено", "a imagem está danificada", "η εικόνα είναι κατεστραμμένη",
        "das Bild ist beschädigt", "l'image est endommagée", "l'image est endommagée", "obraz jest uszkodzony", "зображення пошкоджене";
    wav_not_pcm: "a .wav must be PCM", ".wav 必须是 PCM 格式", ".wav 必須是 PCM 格式", ".wav は PCM である必要があります", ".wav는 PCM이어야 합니다",
        "un .wav debe ser PCM", ".wav должен быть в формате PCM", "um .wav precisa ser PCM", "ένα .wav πρέπει να είναι PCM",
        "eine .wav-Datei muss PCM sein", "un .wav doit être en PCM", "un .wav doit être en PCM", "plik .wav musi być w formacie PCM", ".wav має бути у форматі PCM";
    wav_not_radio: "a radio call clip must be 16-bit mono 24000 Hz PCM", "无线电呼叫片段必须是 16 位单声道 24000 Hz PCM", "無線電呼叫片段必須是 16 位元單聲道 24000 Hz PCM", "無線の呼び出し音声は 16 ビット、モノラル、24000 Hz の PCM である必要があります", "무전 호출 클립은 16비트 모노 24000 Hz PCM이어야 합니다",
        "un clip de radio debe ser PCM mono de 16 bits a 24000 Hz", "радиореплика должна быть 16-битным моно PCM 24000 Гц", "um clipe de rádio precisa ser PCM mono de 16 bits a 24000 Hz", "ένα κλιπ ασυρμάτου πρέπει να είναι PCM mono 16-bit 24000 Hz",
        "ein Funkclip muss 16-Bit-Mono-PCM mit 24000 Hz sein", "un message radio doit être en PCM mono 16 bits à 24000 Hz", "un message radio doit être en PCM mono 16 bits à 24000 Hz", "komunikat radiowy musi być 16-bitowym mono PCM 24000 Hz", "радіорепліка має бути 16-бітним моно PCM 24000 Гц";
    // A machine's page.
    armour_card: "Armour", "装甲", "裝甲", "装甲", "장갑",
        "Blindaje", "Броня", "Blindagem", "Θωράκιση",
        "Panzerung", "Blindage", "Blindage", "Pancerz", "Броня";
    movement_card: "Movement", "机动", "機動", "機動", "기동",
        "Movimiento", "Движение", "Movimento", "Κίνηση",
        "Bewegung", "Déplacement", "Déplacement", "Ruch", "Рух";
    mounts_card: "Rack mounts", "挂架安装点", "掛架安裝點", "ラックのマウント", "랙 마운트",
        "Monturas de contenedor", "Крепления пусковых", "Suportes de lançador", "Βάσεις εκτοξευτών",
        "Gestellhalterungen", "Attaches de rack", "Attaches de rack", "Mocowania zasobników", "Кріплення пускових";
    mount_left: "Left shoulder", "左肩", "左肩", "左肩", "왼쪽 어깨",
        "Hombro izquierdo", "Левое плечо", "Ombro esquerdo", "Αριστερός ώμος",
        "Linke Schulter", "Épaule gauche", "Épaule gauche", "Lewe ramię", "Ліве плече";
    mount_right: "Right shoulder", "右肩", "右肩", "右肩", "오른쪽 어깨",
        "Hombro derecho", "Правое плечо", "Ombro direito", "Δεξιός ώμος",
        "Rechte Schulter", "Épaule droite", "Épaule droite", "Prawe ramię", "Праве плече";
    mount_switch: "Mount a rack", "安装挂架", "安裝掛架", "ラックを取り付ける", "랙 장착",
        "Montar un contenedor", "Крепить пусковую", "Montar um lançador", "Τοποθέτηση βάσης",
        "Gestell montieren", "Monter un rack", "Monter un rack", "Zamocuj zasobnik", "Встановити пускову";
    mount_switch_help: "Lets the hangar offer a pauldron rack on this shoulder, from game 0.7.10.", "让机库可在此肩部提供肩甲挂架（游戏 0.7.10 起）。", "讓機庫可在此肩部提供肩甲掛架（遊戲 0.7.10 起）。", "格納庫でこの肩に肩部ラックを選べるようにします（ゲーム 0.7.10 以降）。", "격납고에서 이 어깨에 어깨 랙을 고를 수 있게 합니다(게임 0.7.10부터).",
        "Permite que el hangar ofrezca un contenedor de hombrera en este hombro, desde el juego 0.7.10.", "Позволяет ангару предлагать наплечную пусковую на это плечо, начиная с версии игры 0.7.10.", "Permite que o hangar ofereça um lançador de ombreira neste ombro, a partir do jogo 0.7.10.", "Επιτρέπει στο υπόστεγο να προσφέρει βάση επωμίδας σε αυτόν τον ώμο, από το παιχνίδι 0.7.10.",
        "Lässt den Hangar ein Schultergestell an dieser Schulter anbieten, ab Spielversion 0.7.10.", "Permet au hangar de proposer un rack d'épaulière sur cette épaule, à partir du jeu 0.7.10.", "Permet au hangar de proposer un rack d'épaulière sur cette épaule, à partir du jeu 0.7.10.", "Pozwala hangarowi zaproponować zasobnik naramienny na tym ramieniu, od wersji gry 0.7.10.", "Дає ангару пропонувати наплічну пускову на це плече, починаючи з версії гри 0.7.10.";
    mount_offset: "Offset x, y, z", "偏移 x、y、z", "偏移 x、y、z", "位置のずれ x、y、z", "오프셋 x, y, z",
        "Posición x, y, z", "Смещение x, y, z", "Deslocamento x, y, z", "Μετατόπιση x, y, z",
        "Versatz x, y, z", "Décalage x, y, z", "Décalage x, y, z", "Przesunięcie x, y, z", "Зсув x, y, z";
    mount_offset_help: "Metres from the pauldron's pivot. x is to the machine's right, y is up and the machine faces -z. The mount swings with the arm.", "距肩甲枢轴的米数。x 朝机体右侧，y 向上，机体朝向 -z。安装点随手臂摆动。", "距肩甲樞軸的公尺數。x 朝機體右側，y 向上，機體朝向 -z。安裝點隨手臂擺動。", "肩部装甲の軸からのメートル。x は機体の右、y は上で、機体は -z を向きます。マウントは腕と一緒に動きます。", "어깨 장갑 축에서의 거리(m)입니다. x는 기체의 오른쪽, y는 위이며 기체는 -z를 향합니다. 마운트는 팔과 함께 움직입니다.",
        "Metros desde el pivote de la hombrera. x es la derecha de la máquina, y arriba y la máquina mira hacia -z. La montura se mueve con el brazo.", "Метры от оси наплечника. x — вправо от машины, y — вверх, машина смотрит в -z. Крепление движется вместе с рукой.", "Metros a partir do pivô da ombreira. x é à direita da máquina, y para cima, e a máquina olha para -z. O suporte balança com o braço.", "Μέτρα από τον άξονα της επωμίδας. x είναι δεξιά του μηχανήματος, y πάνω και το μηχάνημα κοιτά προς -z. Η βάση κινείται με τον βραχίονα.",
        "Meter vom Drehpunkt des Schulterpanzers. x ist rechts der Maschine, y oben, die Maschine blickt nach -z. Die Halterung schwingt mit dem Arm.", "Mètres depuis le pivot de l'épaulière. x vers la droite de la machine, y vers le haut, la machine regarde vers -z. L'attache suit le bras.", "Mètres depuis le pivot de l'épaulière. x vers la droite de la machine, y vers le haut, la machine regarde vers -z. L'attache suit le bras.", "Metry od osi naramiennika. x to prawa strona maszyny, y w górę, a maszyna patrzy w -z. Mocowanie porusza się z ramieniem.", "Метри від осі наплічника. x — праворуч від машини, y — вгору, машина дивиться в -z. Кріплення рухається разом з рукою.";
    mount_rot_help: "Degrees about x, y and z. Missiles leave along the rack's own -z.", "绕 x、y、z 轴的度数。导弹沿挂架自身的 -z 方向飞出。", "繞 x、y、z 軸的度數。飛彈沿掛架自身的 -z 方向飛出。", "x、y、z 軸まわりの角度。ミサイルはラック自身の -z 方向へ飛びます。", "x, y, z 축 기준 각도입니다. 미사일은 랙 자체의 -z 방향으로 나갑니다.",
        "Grados sobre x, y y z. Los misiles salen a lo largo del -z del contenedor.", "Градусы вокруг x, y и z. Ракеты уходят вдоль оси -z самой пусковой.", "Graus em torno de x, y e z. Os mísseis saem pelo -z do lançador.", "Μοίρες γύρω από τους x, y και z. Οι πύραυλοι φεύγουν κατά τον -z της βάσης.",
        "Grad um x, y und z. Raketen starten entlang des -z des Gestells.", "Degrés autour de x, y et z. Les missiles partent selon le -z du rack.", "Degrés autour de x, y et z. Les missiles partent selon le -z du rack.", "Stopnie wokół x, y i z. Rakiety wylatują wzdłuż osi -z zasobnika.", "Градуси навколо x, y та z. Ракети виходять уздовж осі -z самої пускової.";
    mount_copy: "Copy to other side", "复制到另一侧", "複製到另一側", "反対側にコピー", "반대쪽에 복사",
        "Copiar al otro lado", "Копировать на другую сторону", "Copiar para o outro lado", "Αντιγραφή στην άλλη πλευρά",
        "Auf die andere Seite kopieren", "Copier de l'autre côté", "Copier de l'autre côté", "Skopiuj na drugą stronę", "Копіювати на інший бік";
    mount_copy_help: "Gives the other shoulder the mirror image of this mount.", "让另一肩使用此安装点的镜像。", "讓另一肩使用此安裝點的鏡像。", "反対の肩にこのマウントを左右反転して設定します。", "다른 어깨에 이 마운트를 좌우 대칭으로 설정합니다.",
        "Da al otro hombro la imagen reflejada de esta montura.", "Даёт другому плечу зеркальную копию этого крепления.", "Dá ao outro ombro a imagem espelhada deste suporte.", "Δίνει στον άλλο ώμο το κατοπτρικό αυτής της βάσης.",
        "Gibt der anderen Schulter das Spiegelbild dieser Halterung.", "Donne à l'autre épaule le reflet de cette attache.", "Donne à l'autre épaule le reflet de cette attache.", "Daje drugiemu ramieniu lustrzane odbicie tego mocowania.", "Дає іншому плечу дзеркальну копію цього кріплення.";
    mount_dropped: "The game drops this mount. Each offset must be within -10 to 10 and each rotation within -360 to 360.", "游戏会丢弃此安装点。偏移须在 -10 到 10 之间，旋转须在 -360 到 360 之间。", "遊戲會捨棄此安裝點。偏移須在 -10 到 10 之間，旋轉須在 -360 到 360 之間。", "ゲームはこのマウントを無視します。位置は -10～10、回転は -360～360 にしてください。", "게임이 이 마운트를 버립니다. 오프셋은 -10~10, 회전은 -360~360 안이어야 합니다.",
        "El juego descarta esta montura. Cada posición debe estar entre -10 y 10 y cada rotación entre -360 y 360.", "Игра отбрасывает это крепление. Каждое смещение должно быть от -10 до 10, каждый поворот — от -360 до 360.", "O jogo descarta este suporte. Cada deslocamento deve ficar entre -10 e 10 e cada rotação entre -360 e 360.", "Το παιχνίδι απορρίπτει αυτή τη βάση. Κάθε μετατόπιση πρέπει να είναι από -10 έως 10 και κάθε περιστροφή από -360 έως 360.",
        "Das Spiel verwirft diese Halterung. Jeder Versatz muss zwischen -10 und 10 liegen, jede Drehung zwischen -360 und 360.", "Le jeu ignore cette attache. Chaque décalage doit être entre -10 et 10, chaque rotation entre -360 et 360.", "Le jeu ignore cette attache. Chaque décalage doit être entre -10 et 10, chaque rotation entre -360 et 360.", "Gra odrzuca to mocowanie. Każde przesunięcie musi być od -10 do 10, a każdy obrót od -360 do 360.", "Гра відкидає це кріплення. Кожен зсув має бути від -10 до 10, кожен поворот — від -360 до 360.";
    mount_adjust_help: "Show this mount on the F-4 and drag the colored arrows to move it.", "在 F-4 上显示此安装点，拖动彩色箭头移动它。", "在 F-4 上顯示此安裝點，拖曳彩色箭頭移動它。", "F-4 上にこのマウントを表示し、色付きの矢印をドラッグして動かします。", "F-4에 이 마운트를 표시하고 색깔 있는 화살표를 끌어 옮깁니다.",
        "Muestra esta montura en el F-4 y arrastra las flechas de colores para moverla.", "Покажите это крепление на F-4 и тяните цветные стрелки, чтобы двигать его.", "Mostre este suporte no F-4 e arraste as setas coloridas para movê-lo.", "Εμφανίστε αυτή τη βάση στο F-4 και σύρετε τα χρωματιστά βέλη για να τη μετακινήσετε.",
        "Zeige diese Halterung an der F-4 und ziehe die farbigen Pfeile, um sie zu verschieben.", "Affichez cette attache sur le F-4 et faites glisser les flèches colorées pour la déplacer.", "Affichez cette attache sur le F-4 et faites glisser les flèches colorées pour la déplacer.", "Pokaż to mocowanie na F-4 i przeciągaj kolorowe strzałki, aby je przesunąć.", "Покажіть це кріплення на F-4 і тягніть кольорові стрілки, щоб рухати його.";
    mount_needs_kit: "Needs the F-4 body model from the modding kit in the game folder.", "需要游戏文件夹中模组工具包里的 F-4 机体模型。", "需要遊戲資料夾中模組工具包裡的 F-4 機體模型。", "ゲームフォルダーの MOD キットにある F-4 の機体モデルが必要です。", "게임 폴더의 모딩 키트에 있는 F-4 기체 모델이 필요합니다.",
        "Necesita el modelo del cuerpo del F-4 del kit de modding en la carpeta del juego.", "Нужна модель корпуса F-4 из набора моддинга в папке игры.", "Precisa do modelo do corpo do F-4 do kit de modding na pasta do jogo.", "Χρειάζεται το μοντέλο σώματος του F-4 από το modding kit στον φάκελο του παιχνιδιού.",
        "Benötigt das F-4-Rumpfmodell aus dem Modding-Kit im Spielordner.", "Nécessite le modèle de corps du F-4 du kit de modding dans le dossier du jeu.", "Nécessite le modèle de corps du F-4 du kit de modding dans le dossier du jeu.", "Wymaga modelu kadłuba F-4 z zestawu moderskiego w folderze gry.", "Потрібна модель корпусу F-4 з набору моддингу в теці гри.";
    mount_fire: "Missiles", "导弹", "飛彈", "ミサイル", "미사일",
        "Misiles", "Ракеты", "Mísseis", "Πύραυλοι",
        "Raketen", "Missiles", "Missiles", "Rakiety", "Ракети";
    arms_card: "Extra arms", "追加机械臂", "追加機械臂", "追加アーム", "추가 암",
        "Brazos adicionales", "Дополнительные руки", "Braços extras", "Πρόσθετοι βραχίονες",
        "Zusatzarme", "Bras supplémentaires", "Bras supplémentaires", "Dodatkowe ramiona", "Додаткові руки";
    machine_fcs: "This machine aims with", "本机瞄准配置", "本機瞄準設定", "この機体の照準設定", "이 기체의 조준 설정",
        "Esta máquina apunta con", "Эта машина целится с", "Esta máquina mira com", "Αυτό το μηχάνημα σκοπεύει με",
        "Diese Maschine zielt mit", "Cette machine vise avec", "Cette machine vise avec", "Ta maszyna celuje z użyciem", "Ця машина цілиться з";
    machine_fcs_help: "The profile PINTLE AUTO uses on the shoulder pylons, from game 0.7.10.", "肩部挂架的 PINTLE AUTO 使用的配置（游戏 0.7.10 起）。", "肩部掛架的 PINTLE AUTO 使用的設定檔（遊戲 0.7.10 起）。", "肩部パイロンの PINTLE AUTO が使うプロファイルです（ゲーム 0.7.10 以降）。", "어깨 파일런의 PINTLE AUTO가 쓰는 프로필입니다(게임 0.7.10부터).",
        "El perfil que usa PINTLE AUTO en los pilones de hombro, desde el juego 0.7.10.", "Профиль, который PINTLE AUTO использует на плечевых пилонах, с версии игры 0.7.10.", "O perfil que PINTLE AUTO usa nos pilones de ombro, a partir do jogo 0.7.10.", "Το προφίλ που χρησιμοποιεί το PINTLE AUTO στους πυλώνες ώμου, από το παιχνίδι 0.7.10.",
        "Das Profil, das PINTLE AUTO an den Schulterpylonen nutzt, ab Spielversion 0.7.10.", "Le profil utilisé par PINTLE AUTO sur les pylônes d'épaule, à partir du jeu 0.7.10.", "Le profil utilisé par PINTLE AUTO sur les pylônes d'épaule, à partir du jeu 0.7.10.", "Profil używany przez PINTLE AUTO na pylonach naramiennych, od wersji gry 0.7.10.", "Профіль, який PINTLE AUTO використовує на плечових пілонах, з версії гри 0.7.10.";
    add_left_arm: "Add left arm", "添加左臂", "新增左臂", "左アームを追加", "왼쪽 암 추가",
        "Añadir brazo izquierdo", "Добавить левую руку", "Adicionar braço esquerdo", "Προσθήκη αριστερού βραχίονα",
        "Linken Arm hinzufügen", "Ajouter un bras gauche", "Ajouter un bras gauche", "Dodaj lewe ramię", "Додати ліву руку";
    add_right_arm: "Add right arm", "添加右臂", "新增右臂", "右アームを追加", "오른쪽 암 추가",
        "Añadir brazo derecho", "Добавить правую руку", "Adicionar braço direito", "Προσθήκη δεξιού βραχίονα",
        "Rechten Arm hinzufügen", "Ajouter un bras droit", "Ajouter un bras droit", "Dodaj prawe ramię", "Додати праву руку";
    arm_left: "Left arm", "左臂", "左臂", "左アーム", "왼쪽 암",
        "Brazo izquierdo", "Левая рука", "Braço esquerdo", "Αριστερός βραχίονας",
        "Linker Arm", "Bras gauche", "Bras gauche", "Lewe ramię", "Ліва рука";
    arm_right: "Right arm", "右臂", "右臂", "右アーム", "오른쪽 암",
        "Brazo derecho", "Правая рука", "Braço direito", "Δεξιός βραχίονας",
        "Rechter Arm", "Bras droit", "Bras droit", "Prawe ramię", "Права рука";
    remove_arm: "Remove", "移除", "移除", "削除", "제거",
        "Quitar", "Убрать", "Remover", "Αφαίρεση",
        "Entfernen", "Retirer", "Retirer", "Usuń", "Прибрати";
    arm_part: "Hangs on", "安装于", "安裝於", "取り付け先", "장착 위치",
        "Cuelga de", "Крепится к", "Preso em", "Κρέμεται από",
        "Hängt an", "Fixé à", "Fixé à", "Zawieszone na", "Кріпиться до";
    arm_part_help: "The part of the body the arm moves with.", "机械臂随此部位移动。", "機械臂隨此部位移動。", "アームはこの部位と一緒に動きます。", "암은 이 부위와 함께 움직입니다.",
        "La parte del cuerpo con la que se mueve el brazo.", "Часть корпуса, вместе с которой движется рука.", "A parte do corpo com que o braço se move.", "Το μέρος του σώματος με το οποίο κινείται ο βραχίονας.",
        "Der Körperteil, mit dem sich der Arm bewegt.", "La partie du corps avec laquelle le bras bouge.", "La partie du corps avec laquelle le bras bouge.", "Część ciała, z którą porusza się ramię.", "Частина корпусу, разом з якою рухається рука.";
    part_torso: "Torso", "躯干", "軀幹", "胴体", "몸통",
        "Torso", "Торс", "Torso", "Κορμός",
        "Torso", "Torse", "Torse", "Tułów", "Торс";
    part_hips: "Hips", "腰部", "腰部", "腰", "허리",
        "Cadera", "Таз", "Quadril", "Γοφοί",
        "Hüfte", "Hanches", "Hanches", "Biodra", "Стегна";
    arm_offset: "Mount point", "安装点", "安裝點", "取り付け位置", "장착 지점",
        "Punto de montaje", "Точка крепления", "Ponto de montagem", "Σημείο στήριξης",
        "Befestigungspunkt", "Point de fixation", "Point de fixation", "Punkt mocowania", "Точка кріплення";
    arm_offset_help: "Metres from the part's own origin, each within 10. x is to the machine's right, y is up and the machine faces -z.", "距该部位原点的米数，各轴在 10 以内。x 朝机体右侧，y 向上，机体朝向 -z。", "距該部位原點的公尺數，各軸在 10 以內。x 朝機體右側，y 向上，機體朝向 -z。", "部位の原点からのメートル。各軸 10 以内です。x は機体の右、y は上で、機体は -z を向きます。", "부위 원점에서의 거리(m)이며 각 축은 10 이내입니다. x는 기체의 오른쪽, y는 위이며 기체는 -z를 향합니다.",
        "Metros desde el origen de la parte, cada uno dentro de 10. x es la derecha de la máquina, y arriba y la máquina mira hacia -z.", "Метры от начала координат части, каждое не более 10. x — вправо от машины, y — вверх, машина смотрит в -z.", "Metros a partir da origem da parte, cada um até 10. x é à direita da máquina, y para cima, e a máquina olha para -z.", "Μέτρα από την αρχή του μέρους, καθένα έως 10. x είναι δεξιά του μηχανήματος, y πάνω και το μηχάνημα κοιτά προς -z.",
        "Meter vom Ursprung des Teils, jeweils höchstens 10. x ist rechts der Maschine, y oben, die Maschine blickt nach -z.", "Mètres depuis l'origine de la partie, 10 au plus chacun. x vers la droite de la machine, y vers le haut, la machine regarde vers -z.", "Mètres depuis l'origine de la partie, 10 au plus chacun. x vers la droite de la machine, y vers le haut, la machine regarde vers -z.", "Metry od początku układu części, każdy najwyżej 10. x to prawa strona maszyny, y w górę, a maszyna patrzy w -z.", "Метри від початку координат частини, кожне не більше 10. x — праворуч від машини, y — вгору, машина дивиться в -z.";
    arm_rot_help: "Degrees about x, y and z. The mast rises along the mount's +y, and the gun faces its -z.", "绕 x、y、z 轴的度数。支柱沿安装点的 +y 方向伸出，枪口朝向其 -z。", "繞 x、y、z 軸的度數。支柱沿安裝點的 +y 方向伸出，槍口朝向其 -z。", "x、y、z 軸まわりの角度。マストは取り付け部の +y に伸び、銃は -z を向きます。", "x, y, z 축 기준 각도입니다. 마스트는 장착부의 +y 방향으로 뻗고 총은 -z를 향합니다.",
        "Grados sobre x, y y z. El mástil sube por el +y de la montura y el arma mira hacia su -z.", "Градусы вокруг x, y и z. Мачта поднимается вдоль +y крепления, оружие смотрит в его -z.", "Graus em torno de x, y e z. O mastro sobe pelo +y do suporte, e a arma aponta para o -z dele.", "Μοίρες γύρω από τους x, y και z. Ο ιστός υψώνεται κατά τον +y της βάσης και το όπλο κοιτά τον -z της.",
        "Grad um x, y und z. Der Mast ragt entlang des +y der Halterung, die Waffe zeigt nach deren -z.", "Degrés autour de x, y et z. Le mât monte selon le +y de l'attache et l'arme pointe vers son -z.", "Degrés autour de x, y et z. Le mât monte selon le +y de l'attache et l'arme pointe vers son -z.", "Stopnie wokół x, y i z. Maszt wznosi się wzdłuż +y mocowania, a broń patrzy w jego -z.", "Градуси навколо x, y та z. Щогла здіймається вздовж +y кріплення, зброя дивиться в його -z.";
    arm_reach: "Reach", "伸展长度", "伸展長度", "リーチ", "뻗는 길이",
        "Extensión", "Вылет", "Alcance", "Έκταση",
        "Ausladung", "Portée", "Portée", "Wysięg", "Виліт";
    arm_reach_help: "The length of the mast in metres. The gun sits at its tip.", "支柱长度（米）。枪位于其顶端。", "支柱長度（公尺）。槍位於其頂端。", "マストの長さ（m）。銃は先端に付きます。", "마스트 길이(m)입니다. 총은 끝에 달립니다.",
        "La longitud del mástil en metros. El arma va en su punta.", "Длина мачты в метрах. Оружие на её конце.", "O comprimento do mastro em metros. A arma fica na ponta.", "Το μήκος του ιστού σε μέτρα. Το όπλο βρίσκεται στην άκρη του.",
        "Die Länge des Masts in Metern. Die Waffe sitzt an der Spitze.", "La longueur du mât en mètres. L'arme est à son extrémité.", "La longueur du mât en mètres. L'arme est à son extrémité.", "Długość masztu w metrach. Broń siedzi na jego końcu.", "Довжина щогли в метрах. Зброя на її кінці.";
    arm_stow: "Stow angle", "收起角度", "收起角度", "格納角度", "수납 각도",
        "Ángulo de guardado", "Угол укладки", "Ângulo de recolhimento", "Γωνία αποθήκευσης",
        "Verstauwinkel", "Angle de repli", "Angle de repli", "Kąt złożenia", "Кут складання";
    arm_stow_help: "How far the mast swings back to stow, in degrees.", "收起时支柱向后摆动的角度。", "收起時支柱向後擺動的角度。", "格納時にマストが後ろへ回る角度です。", "수납할 때 마스트가 뒤로 젖혀지는 각도입니다.",
        "Cuánto se echa atrás el mástil al guardarse, en grados.", "Насколько мачта отклоняется назад при укладке, в градусах.", "Quanto o mastro recua para se recolher, em graus.", "Πόσο γέρνει πίσω ο ιστός για να αποθηκευτεί, σε μοίρες.",
        "Wie weit der Mast zum Verstauen zurückschwingt, in Grad.", "De combien le mât bascule en arrière pour se replier, en degrés.", "De combien le mât bascule en arrière pour se replier, en degrés.", "O ile maszt odchyla się do tyłu przy składaniu, w stopniach.", "Наскільки щогла відхиляється назад під час складання, у градусах.";
    arm_turn: "Turn", "水平转角", "水平轉角", "旋回", "좌우 회전",
        "Giro", "Поворот", "Giro", "Στροφή",
        "Drehung", "Rotation", "Rotation", "Skręt", "Поворот";
    arm_turn_help: "The lowest and highest angle the gun turns from forward, in degrees. Positive is to the left.", "枪从正前方水平转动的最小和最大角度。正值向左。", "槍從正前方水平轉動的最小和最大角度。正值向左。", "銃が正面から旋回できる最小と最大の角度です。正の値は左です。", "총이 정면에서 좌우로 도는 최소와 최대 각도입니다. 양수는 왼쪽입니다.",
        "El ángulo mínimo y máximo que el arma gira desde el frente, en grados. Positivo es a la izquierda.", "Наименьший и наибольший угол поворота оружия от направления вперёд, в градусах. Положительный — влево.", "O menor e o maior ângulo que a arma gira a partir da frente, em graus. Positivo é para a esquerda.", "Η μικρότερη και μεγαλύτερη γωνία που στρέφεται το όπλο από εμπρός, σε μοίρες. Θετική είναι αριστερά.",
        "Kleinster und größter Drehwinkel der Waffe von vorn, in Grad. Positiv ist links.", "L'angle minimal et maximal de rotation de l'arme depuis l'avant, en degrés. Positif vers la gauche.", "L'angle minimal et maximal de rotation de l'arme depuis l'avant, en degrés. Positif vers la gauche.", "Najmniejszy i największy kąt obrotu broni od przodu, w stopniach. Dodatni to w lewo.", "Найменший і найбільший кут повороту зброї від напрямку вперед, у градусах. Додатний — ліворуч.";
    arm_tilt: "Tilt", "俯仰", "俯仰", "俯仰", "상하 각도",
        "Inclinación", "Наклон", "Inclinação", "Κλίση",
        "Neigung", "Inclinaison", "Inclinaison", "Nachylenie", "Нахил";
    arm_tilt_help: "The lowest and highest angle the gun points down and up, in degrees.", "枪俯仰的最小和最大角度。", "槍俯仰的最小和最大角度。", "銃が下と上を向ける最小と最大の角度です。", "총이 아래와 위로 향하는 최소와 최대 각도입니다.",
        "El ángulo mínimo y máximo que el arma apunta abajo y arriba, en grados.", "Наименьший и наибольший угол наведения вниз и вверх, в градусах.", "O menor e o maior ângulo que a arma aponta para baixo e para cima, em graus.", "Η μικρότερη και μεγαλύτερη γωνία που σκοπεύει το όπλο κάτω και πάνω, σε μοίρες.",
        "Kleinster und größter Winkel, in dem die Waffe nach unten und oben zeigt, in Grad.", "L'angle minimal et maximal de pointage vers le bas et le haut, en degrés.", "L'angle minimal et maximal de pointage vers le bas et le haut, en degrés.", "Najmniejszy i największy kąt celowania w dół i w górę, w stopniach.", "Найменший і найбільший кут наведення вниз і вгору, у градусах.";
    arm_fcs: "Aim profile", "瞄准配置", "瞄準設定", "照準設定", "조준 설정",
        "Perfil de puntería", "Профиль прицеливания", "Perfil de mira", "Προφίλ σκόπευσης",
        "Zielprofil", "Profil de visée", "Profil de visée", "Profil celowania", "Профіль прицілювання";
    arm_fcs_help: "How well this arm aims by itself.", "此机械臂自动瞄准的能力。", "此機械臂自動瞄準的能力。", "このアームの自動照準の性能です。", "이 암의 자동 조준 성능입니다.",
        "Lo bien que este brazo apunta por sí mismo.", "Насколько хорошо эта рука целится сама.", "Quão bem este braço mira sozinho.", "Πόσο καλά σκοπεύει μόνος του αυτός ο βραχίονας.",
        "Wie gut dieser Arm selbst zielt.", "La qualité de la visée autonome de ce bras.", "La qualité de la visée autonome de ce bras.", "Jak dobrze to ramię samo celuje.", "Наскільки добре ця рука цілиться сама.";
    arm_dropped: "The game drops this arm. Each mount point number must be within -10 to 10 and each rotation within -360 to 360.", "游戏会丢弃此机械臂。安装点各值须在 -10 到 10 之间，旋转须在 -360 到 360 之间。", "遊戲會捨棄此機械臂。安裝點各值須在 -10 到 10 之間，旋轉須在 -360 到 360 之間。", "ゲームはこのアームを無視します。取り付け位置は -10～10、回転は -360～360 にしてください。", "게임이 이 암을 버립니다. 장착 지점은 -10~10, 회전은 -360~360 안이어야 합니다.",
        "El juego descarta este brazo. Cada número del punto de montaje debe estar entre -10 y 10 y cada rotación entre -360 y 360.", "Игра отбрасывает эту руку. Каждое число точки крепления должно быть от -10 до 10, каждый поворот — от -360 до 360.", "O jogo descarta este braço. Cada número do ponto de montagem deve ficar entre -10 e 10 e cada rotação entre -360 e 360.", "Το παιχνίδι απορρίπτει αυτόν τον βραχίονα. Κάθε αριθμός του σημείου στήριξης πρέπει να είναι από -10 έως 10 και κάθε περιστροφή από -360 έως 360.",
        "Das Spiel verwirft diesen Arm. Jede Zahl des Befestigungspunkts muss zwischen -10 und 10 liegen, jede Drehung zwischen -360 und 360.", "Le jeu ignore ce bras. Chaque valeur du point de fixation doit être entre -10 et 10, chaque rotation entre -360 et 360.", "Le jeu ignore ce bras. Chaque valeur du point de fixation doit être entre -10 et 10, chaque rotation entre -360 et 360.", "Gra odrzuca to ramię. Każda liczba punktu mocowania musi być od -10 do 10, a każdy obrót od -360 do 360.", "Гра відкидає цю руку. Кожне число точки кріплення має бути від -10 до 10, кожен поворот — від -360 до 360.";
    arm_turn_crossed: "Turn's first number is above its second, so the game uses its default.", "水平转角的第一个值大于第二个值，游戏将使用默认值。", "水平轉角的第一個值大於第二個值，遊戲將使用預設值。", "旋回の 1 つ目の値が 2 つ目より大きいため、ゲームは既定値を使います。", "좌우 회전의 첫 값이 둘째 값보다 커서 게임이 기본값을 씁니다.",
        "El primer número de Giro es mayor que el segundo, así que el juego usa su valor por defecto.", "Первое число поворота больше второго, поэтому игра берёт значение по умолчанию.", "O primeiro número de Giro é maior que o segundo, então o jogo usa o padrão.", "Ο πρώτος αριθμός της Στροφής είναι μεγαλύτερος από τον δεύτερο, οπότε το παιχνίδι χρησιμοποιεί την προεπιλογή.",
        "Die erste Zahl der Drehung liegt über der zweiten, das Spiel nutzt daher seinen Standard.", "Le premier nombre de Rotation dépasse le second, le jeu utilise donc sa valeur par défaut.", "Le premier nombre de Rotation dépasse le second, le jeu utilise donc sa valeur par défaut.", "Pierwsza liczba Skrętu jest większa od drugiej, więc gra użyje wartości domyślnej.", "Перше число повороту більше за друге, тому гра бере типове значення.";
    arm_tilt_crossed: "Tilt's first number is above its second, so the game uses its default.", "俯仰的第一个值大于第二个值，游戏将使用默认值。", "俯仰的第一個值大於第二個值，遊戲將使用預設值。", "俯仰の 1 つ目の値が 2 つ目より大きいため、ゲームは既定値を使います。", "상하 각도의 첫 값이 둘째 값보다 커서 게임이 기본값을 씁니다.",
        "El primer número de Inclinación es mayor que el segundo, así que el juego usa su valor por defecto.", "Первое число наклона больше второго, поэтому игра берёт значение по умолчанию.", "O primeiro número de Inclinação é maior que o segundo, então o jogo usa o padrão.", "Ο πρώτος αριθμός της Κλίσης είναι μεγαλύτερος από τον δεύτερο, οπότε το παιχνίδι χρησιμοποιεί την προεπιλογή.",
        "Die erste Zahl der Neigung liegt über der zweiten, das Spiel nutzt daher seinen Standard.", "Le premier nombre d'Inclinaison dépasse le second, le jeu utilise donc sa valeur par défaut.", "Le premier nombre d'Inclinaison dépasse le second, le jeu utilise donc sa valeur par défaut.", "Pierwsza liczba Nachylenia jest większa od drugiej, więc gra użyje wartości domyślnej.", "Перше число нахилу більше за друге, тому гра бере типове значення.";
    arm_adjust_help: "Show this arm's mount on the F-4 and drag the colored arrows to move it.", "在 F-4 上显示此机械臂的安装点，拖动彩色箭头移动它。", "在 F-4 上顯示此機械臂的安裝點，拖曳彩色箭頭移動它。", "F-4 上にこのアームの取り付け位置を表示し、色付きの矢印をドラッグして動かします。", "F-4에 이 암의 장착 지점을 표시하고 색깔 있는 화살표를 끌어 옮깁니다.",
        "Muestra la montura de este brazo en el F-4 y arrastra las flechas de colores para moverla.", "Покажите крепление этой руки на F-4 и тяните цветные стрелки, чтобы двигать его.", "Mostre o suporte deste braço no F-4 e arraste as setas coloridas para movê-lo.", "Εμφανίστε τη βάση αυτού του βραχίονα στο F-4 και σύρετε τα χρωματιστά βέλη για να τη μετακινήσετε.",
        "Zeige die Halterung dieses Arms an der F-4 und ziehe die farbigen Pfeile, um sie zu verschieben.", "Affichez l'attache de ce bras sur le F-4 et faites glisser les flèches colorées pour la déplacer.", "Affichez l'attache de ce bras sur le F-4 et faites glisser les flèches colorées pour la déplacer.", "Pokaż mocowanie tego ramienia na F-4 i przeciągaj kolorowe strzałki, aby je przesunąć.", "Покажіть кріплення цієї руки на F-4 і тягніть кольорові стрілки, щоб рухати його.";
    arm_fire: "Gun forward", "枪口朝向", "槍口朝向", "銃の正面", "총 정면",
        "Cañón hacia delante", "Оружие вперёд", "Arma para a frente", "Όπλο προς τα εμπρός",
        "Waffe nach vorn", "Arme vers l'avant", "Arme vers l'avant", "Broń w przód", "Зброя вперед";
    fcs_profiles_title: "FCS profiles", "火控配置", "火控設定檔", "FCS プロファイル", "FCS 프로필",
        "Perfiles FCS", "Профили FCS", "Perfis FCS", "Προφίλ FCS",
        "FCS-Profile", "Profils FCS", "Profils FCS", "Profile FCS", "Профілі FCS";
    badge_fcs: "FCS", "火控", "火控", "FCS", "FCS",
        "FCS", "FCS", "FCS", "FCS",
        "FCS", "FCS", "FCS", "FCS", "FCS";
    add_fcs: "FCS profiles", "火控配置", "火控設定檔", "FCS プロファイル", "FCS 프로필",
        "Perfiles FCS", "Профили FCS", "Perfis FCS", "Προφίλ FCS",
        "FCS-Profile", "Profils FCS", "Profils FCS", "Profile FCS", "Профілі FCS";
    fcs_profile: "Profile", "配置", "設定檔", "プロファイル", "프로필",
        "Perfil", "Профиль", "Perfil", "Προφίλ",
        "Profil", "Profil", "Profil", "Profil", "Профіль";
    fcs_new_hint: "New profile name", "新配置名称", "新設定檔名稱", "新しいプロファイル名", "새 프로필 이름",
        "Nombre del nuevo perfil", "Имя нового профиля", "Nome do novo perfil", "Όνομα νέου προφίλ",
        "Name des neuen Profils", "Nom du nouveau profil", "Nom du nouveau profil", "Nazwa nowego profilu", "Назва нового профілю";
    fcs_new: "New profile", "新建配置", "新增設定檔", "新規プロファイル", "새 프로필",
        "Perfil nuevo", "Новый профиль", "Novo perfil", "Νέο προφίλ",
        "Neues Profil", "Nouveau profil", "Nouveau profil", "Nowy profil", "Новий профіль";
    fcs_remove: "Remove profile", "删除配置", "刪除設定檔", "プロファイルを削除", "프로필 삭제",
        "Eliminar perfil", "Удалить профиль", "Remover perfil", "Αφαίρεση προφίλ",
        "Profil entfernen", "Supprimer le profil", "Supprimer le profil", "Usuń profil", "Вилучити профіль";
    fcs_standard_note: "standard is the game's own profile. Changing it changes every machine.", "standard 是游戏自带的配置。更改它会影响所有机体。", "standard 是遊戲內建的設定檔。變更它會影響所有機體。", "standard はゲーム本来のプロファイルです。変更するとすべての機体に影響します。", "standard는 게임 기본 프로필입니다. 바꾸면 모든 기체에 적용됩니다.",
        "standard es el perfil propio del juego. Cambiarlo cambia todas las máquinas.", "standard — это профиль самой игры. Его изменение затрагивает все машины.", "standard é o perfil do próprio jogo. Mudá-lo muda todas as máquinas.", "Το standard είναι το προφίλ του ίδιου του παιχνιδιού. Η αλλαγή του αλλάζει κάθε μηχάνημα.",
        "standard ist das Profil des Spiels. Eine Änderung betrifft jede Maschine.", "standard est le profil du jeu. Le modifier change toutes les machines.", "standard est le profil du jeu. Le modifier change toutes les machines.", "standard to profil samej gry. Jego zmiana zmienia każdą maszynę.", "standard — це профіль самої гри. Його зміна зачіпає кожну машину.";
    fcs_id_empty: "Type a name.", "请输入名称。", "請輸入名稱。", "名前を入力してください。", "이름을 입력하세요.",
        "Escribe un nombre.", "Введите имя.", "Digite um nome.", "Πληκτρολογήστε ένα όνομα.",
        "Gib einen Namen ein.", "Saisissez un nom.", "Saisissez un nom.", "Wpisz nazwę.", "Введіть назву.";
    fcs_id_too_long: "A name has 40 characters at most.", "名称最多 40 个字符。", "名稱最多 40 個字元。", "名前は40文字までです。", "이름은 최대 40자입니다.",
        "Un nombre tiene 40 caracteres como máximo.", "Имя — не более 40 символов.", "Um nome tem no máximo 40 caracteres.", "Ένα όνομα έχει το πολύ 40 χαρακτήρες.",
        "Ein Name hat höchstens 40 Zeichen.", "Un nom compte 40 caractères au plus.", "Un nom compte 40 caractères au plus.", "Nazwa ma najwyżej 40 znaków.", "Назва — щонайбільше 40 символів.";
    fcs_id_note: "The game reads about and names that start with _ as notes.", "游戏将 about 和以 _ 开头的名称视为备注。", "遊戲將 about 和以 _ 開頭的名稱視為備註。", "ゲームは about と _ で始まる名前をメモとして扱います。", "게임은 about과 _로 시작하는 이름을 메모로 읽습니다.",
        "El juego lee about y los nombres que empiezan por _ como notas.", "Игра читает about и имена, начинающиеся с _, как заметки.", "O jogo lê about e nomes que começam com _ como anotações.", "Το παιχνίδι διαβάζει το about και τα ονόματα που αρχίζουν με _ ως σημειώσεις.",
        "Das Spiel liest about und Namen, die mit _ beginnen, als Notizen.", "Le jeu lit about et les noms commençant par _ comme des notes.", "Le jeu lit about et les noms commençant par _ comme des notes.", "Gra traktuje about i nazwy zaczynające się od _ jako notatki.", "Гра читає about і назви, що починаються з _, як нотатки.";
    fcs_id_taken: "There is already a profile with that name.", "已有同名配置。", "已有同名設定檔。", "同じ名前のプロファイルがあります。", "같은 이름의 프로필이 있습니다.",
        "Ya existe un perfil con ese nombre.", "Профиль с таким именем уже есть.", "Já existe um perfil com esse nome.", "Υπάρχει ήδη προφίλ με αυτό το όνομα.",
        "Es gibt bereits ein Profil mit diesem Namen.", "Un profil porte déjà ce nom.", "Un profil porte déjà ce nom.", "Profil o tej nazwie już istnieje.", "Профіль із такою назвою вже є.";
    fcs_aiming_card: "Aiming", "瞄准", "瞄準", "照準", "조준",
        "Puntería", "Прицеливание", "Mira", "Σκόπευση",
        "Zielen", "Visée", "Visée", "Celowanie", "Прицілювання";
    fcs_choosing_card: "Choosing a target", "目标选择", "目標選擇", "目標の選択", "표적 선택",
        "Elección de objetivo", "Выбор цели", "Escolha de alvo", "Επιλογή στόχου",
        "Zielwahl", "Choix de la cible", "Choix de la cible", "Wybór celu", "Вибір цілі";
    fcs_classes_card: "BETA classes", "BETA 级别", "BETA 級別", "BETA の級", "BETA 등급",
        "Clases de BETA", "Классы БЕТА", "Classes de BETA", "Κλάσεις BETA",
        "BETA-Klassen", "Classes de BETA", "Classes de BETA", "Klasy BETA", "Класи BETA";
    fcs_class: "BETA class", "BETA 级别", "BETA 級別", "BETA の級", "BETA 등급",
        "Clase de BETA", "Класс БЕТА", "Classe de BETA", "Κλάση BETA",
        "BETA-Klasse", "Classe de BETA", "Classe de BETA", "Klasa BETA", "Клас BETA";
    fcs_score: "Score", "分值", "分值", "評価値", "점수",
        "Puntuación", "Оценка", "Pontuação", "Βαθμός",
        "Wertung", "Score", "Score", "Ocena", "Оцінка";
    fcs_range: "Range", "射程", "射程", "射程", "사거리",
        "Alcance", "Дальность", "Alcance", "Εμβέλεια",
        "Reichweite", "Portée", "Portée", "Zasięg", "Дальність";
    fcs_never: "never", "从不", "從不", "撃たない", "안 쏨",
        "nunca", "никогда", "nunca", "ποτέ",
        "nie", "jamais", "jamais", "nigdy", "ніколи";
    fcs_classes_note: "A class needs a score and a range to be fired on. A range of 0 stops fire on it.", "级别同时有分值和射程才会被射击。射程设为 0 即停止射击。", "級別同時有分值和射程才會被射擊。射程設為 0 即停止射擊。", "評価値と射程の両方がある級だけを撃ちます。射程を 0 にすると撃ちません。", "점수와 사거리가 모두 있는 등급만 쏩니다. 사거리를 0으로 하면 쏘지 않습니다.",
        "Una clase necesita puntuación y alcance para que le disparen. Un alcance de 0 detiene el fuego contra ella.", "Чтобы по классу стреляли, нужны оценка и дальность. Дальность 0 прекращает огонь по нему.", "Uma classe precisa de pontuação e alcance para ser alvejada. Alcance 0 para o fogo nela.", "Μια κλάση χρειάζεται βαθμό και εμβέλεια για να της ρίχνουν. Εμβέλεια 0 σταματά τα πυρά πάνω της.",
        "Eine Klasse braucht Wertung und Reichweite, um beschossen zu werden. Reichweite 0 stellt das Feuer ein.", "Il faut un score et une portée pour tirer sur une classe. Une portée de 0 arrête le tir.", "Il faut un score et une portée pour tirer sur une classe. Une portée de 0 arrête le tir.", "Aby strzelać do klasy, potrzebne są ocena i zasięg. Zasięg 0 wstrzymuje ogień.", "Щоб по класу стріляли, потрібні оцінка й дальність. Дальність 0 припиняє вогонь по ньому.";
    fcs_scan: "Look for targets every", "搜索目标间隔", "搜索目標間隔", "索敵の間隔", "표적 탐색 간격",
        "Buscar objetivos cada", "Искать цели каждые", "Procurar alvos a cada", "Αναζήτηση στόχων κάθε",
        "Ziele suchen alle", "Chercher des cibles toutes les", "Chercher des cibles toutes les", "Szukaj celów co", "Шукати цілі кожні";
    fcs_scan_help: "Seconds between looks for targets.", "两次搜索目标之间的秒数。", "兩次搜索目標之間的秒數。", "目標を探す間隔（秒）です。", "표적을 찾는 간격(초)입니다.",
        "Segundos entre búsquedas de objetivos.", "Секунды между поисками целей.", "Segundos entre buscas por alvos.", "Δευτερόλεπτα ανάμεσα στις αναζητήσεις στόχων.",
        "Sekunden zwischen Zielsuchen.", "Secondes entre deux recherches de cibles.", "Secondes entre deux recherches de cibles.", "Sekundy między szukaniem celów.", "Секунди між пошуками цілей.";
    fcs_los: "Clear-line checks a look", "每次视线检查数", "每次視線檢查數", "1回の射線確認数", "탐색당 사선 확인 수",
        "Comprobaciones de línea despejada por búsqueda", "Проверок видимости за поиск", "Checagens de linha livre por busca", "Έλεγχοι καθαρής γραμμής ανά αναζήτηση",
        "Sichtlinienprüfungen je Suche", "Vérifications de ligne de tir par recherche", "Vérifications de ligne de tir par recherche", "Sprawdzenia linii strzału na szukanie", "Перевірок лінії вогню за пошук";
    fcs_los_help: "How many targets it checks for a clear line each look, the best first.", "每次搜索时按优先顺序检查多少个目标的视线。", "每次搜索時按優先順序檢查多少個目標的視線。", "索敵ごとに、評価の高い順で射線を確認する目標の数です。", "탐색할 때마다 점수가 높은 순으로 사선을 확인하는 표적 수입니다.",
        "En cuántos objetivos comprueba la línea despejada en cada búsqueda, los mejores primero.", "Сколько целей проверяется на чистую линию огня за поиск, начиная с лучших.", "Quantos alvos ele checa por linha livre a cada busca, os melhores primeiro.", "Πόσους στόχους ελέγχει για καθαρή γραμμή σε κάθε αναζήτηση, πρώτα τους καλύτερους.",
        "Wie viele Ziele je Suche auf freie Schusslinie geprüft werden, die besten zuerst.", "Le nombre de cibles dont la ligne de tir est vérifiée à chaque recherche, les meilleures d'abord.", "Le nombre de cibles dont la ligne de tir est vérifiée à chaque recherche, les meilleures d'abord.", "Ile celów sprawdza pod kątem czystej linii przy każdym szukaniu, od najlepszych.", "Скільки цілей перевіряє на чисту лінію вогню за пошук, починаючи з найкращих.";
    fcs_slew: "Turn speed", "转动速度", "轉動速度", "旋回速度", "회전 속도",
        "Velocidad de giro", "Скорость поворота", "Velocidade de giro", "Ταχύτητα στροφής",
        "Drehtempo", "Vitesse de rotation", "Vitesse de rotation", "Szybkość obrotu", "Швидкість повороту";
    fcs_slew_help: "Degrees a second the gun turns to follow its target.", "枪跟随目标每秒转动的度数。", "槍跟隨目標每秒轉動的度數。", "銃が目標を追う1秒あたりの角度です。", "총이 표적을 따라 1초에 도는 각도입니다.",
        "Grados por segundo que gira el arma para seguir a su objetivo.", "Градусы в секунду, с которыми оружие следует за целью.", "Graus por segundo que a arma gira para seguir o alvo.", "Μοίρες το δευτερόλεπτο που στρέφεται το όπλο για να ακολουθεί τον στόχο.",
        "Grad pro Sekunde, mit denen die Waffe dem Ziel folgt.", "Degrés par seconde de rotation de l'arme pour suivre sa cible.", "Degrés par seconde de rotation de l'arme pour suivre sa cible.", "Stopnie na sekundę, z jakimi broń podąża za celem.", "Градуси за секунду, з якими зброя стежить за ціллю.";
    fcs_fire: "Fires within", "开火角度", "開火角度", "射撃開始角度", "사격 허용 각도",
        "Dispara dentro de", "Огонь в пределах", "Dispara dentro de", "Ρίχνει εντός",
        "Feuert innerhalb von", "Tire à moins de", "Tire à moins de", "Strzela w obrębie", "Вогонь у межах";
    fcs_fire_help: "It fires once the barrel is this near the target.", "枪管与目标的夹角小于此值时开火。", "槍管與目標的夾角小於此值時開火。", "銃身が目標にこの角度まで近づくと撃ちます。", "총열이 표적에 이만큼 가까워지면 쏩니다.",
        "Dispara cuando el cañón está así de cerca del objetivo.", "Стреляет, когда ствол настолько близко к цели.", "Atira quando o cano está assim tão perto do alvo.", "Ρίχνει όταν η κάννη είναι τόσο κοντά στον στόχο.",
        "Feuert, sobald der Lauf so nah am Ziel ist.", "Il tire quand le canon est aussi proche de la cible.", "Il tire quand le canon est aussi proche de la cible.", "Strzela, gdy lufa jest tak blisko celu.", "Стріляє, коли ствол настільки близько до цілі.";
    fcs_settle: "Hold after switching", "换目标后停火", "換目標後停火", "切替後の待機", "표적 전환 후 대기",
        "Espera tras cambiar", "Пауза после смены", "Espera após trocar", "Αναμονή μετά την αλλαγή",
        "Pause nach Wechsel", "Attente après changement", "Attente après changement", "Zwłoka po zmianie", "Пауза після зміни";
    fcs_settle_help: "Seconds it holds fire after switching to a target far off its aim.", "切换到偏离较远的目标后停火的秒数。", "切換到偏離較遠的目標後停火的秒數。", "照準から大きく離れた目標に切り替えた後、射撃を待つ秒数です。", "조준에서 멀리 떨어진 표적으로 바꾼 뒤 사격을 멈추는 시간(초)입니다.",
        "Segundos que retiene el fuego tras cambiar a un objetivo muy desviado de su puntería.", "Секунды без огня после смены на цель далеко от прицела.", "Segundos sem atirar após trocar para um alvo longe da mira.", "Δευτερόλεπτα που δεν ρίχνει αφού αλλάξει σε στόχο πολύ μακριά από τη σκόπευση.",
        "Sekunden Feuerpause nach Wechsel auf ein weit abseits liegendes Ziel.", "Secondes sans tirer après être passé à une cible loin de la visée.", "Secondes sans tirer après être passé à une cible loin de la visée.", "Ile sekund wstrzymuje ogień po przejściu na cel daleko od celownika.", "Скільки секунд не стріляє після переходу на ціль далеко від прицілу.";
    fcs_spread: "Extra spread", "额外散布", "額外散布", "追加の拡散", "추가 탄퍼짐",
        "Dispersión extra", "Дополнительный разброс", "Dispersão extra", "Πρόσθετη διασπορά",
        "Zusätzliche Streuung", "Dispersion en plus", "Dispersion en plus", "Dodatkowy rozrzut", "Додатковий розкид";
    fcs_spread_help: "Radians the rounds open wider than the gun's own spread.", "在枪本身散布之上增加的弧度。", "在槍本身散布之上增加的弧度。", "銃本来の拡散に加わるラジアンです。", "총 자체의 탄퍼짐에 더해지는 라디안입니다.",
        "Radianes que se abren los disparos por encima de la dispersión del arma.", "На сколько радиан расходятся выстрелы сверх разброса оружия.", "Radianos que os tiros abrem além da dispersão da arma.", "Ακτίνια που ανοίγουν οι βολές πέρα από τη διασπορά του όπλου.",
        "Radiant, um die die Schüsse über die Waffenstreuung hinaus streuen.", "Radians d'ouverture des tirs au-delà de la dispersion de l'arme.", "Radians d'ouverture des tirs au-delà de la dispersion de l'arme.", "O ile radianów pociski rozchodzą się ponad rozrzut broni.", "На скільки радіанів постріли розходяться понад розкид зброї.";
    fcs_grace: "Gives up after", "放弃目标时间", "放棄目標時間", "追跡をやめる時間", "표적 포기 시간",
        "Abandona tras", "Сдаётся через", "Desiste após", "Εγκαταλείπει μετά από",
        "Gibt auf nach", "Abandonne après", "Abandonne après", "Rezygnuje po", "Відмовляється через";
    fcs_grace_help: "Seconds a target can be out of sight or reach before it is given up.", "目标脱离视线或射界多少秒后放弃。", "目標脫離視線或射界多少秒後放棄。", "目標が見えない、または届かない状態がこの秒数続くと追跡をやめます。", "표적이 보이지 않거나 닿지 않는 상태가 이 시간(초) 이어지면 포기합니다.",
        "Segundos que un objetivo puede estar fuera de vista o alcance antes de abandonarlo.", "Сколько секунд цель может быть вне видимости или досягаемости, прежде чем её бросят.", "Segundos que um alvo pode ficar fora de vista ou alcance antes de ser abandonado.", "Δευτερόλεπτα που ένας στόχος μπορεί να είναι εκτός θέας ή εμβέλειας πριν εγκαταλειφθεί.",
        "Sekunden, die ein Ziel außer Sicht oder Reichweite sein darf, bevor es aufgegeben wird.", "Secondes qu'une cible peut rester hors de vue ou de portée avant abandon.", "Secondes qu'une cible peut rester hors de vue ou de portée avant abandon.", "Ile sekund cel może być niewidoczny lub poza zasięgiem, zanim zostanie porzucony.", "Скільки секунд ціль може бути поза видимістю чи досяжністю, перш ніж її покинуть.";
    fcs_keep: "Keeps target unless", "保持目标倍率", "保持目標倍率", "目標を保持する倍率", "표적 유지 배수",
        "Mantiene objetivo salvo que", "Держит цель, пока другая не лучше в", "Mantém o alvo, a menos que", "Κρατά τον στόχο εκτός αν",
        "Behält Ziel, außer", "Garde sa cible sauf si", "Garde sa cible sauf si", "Trzyma cel, chyba że", "Тримає ціль, якщо інша не краща в";
    fcs_keep_help: "It keeps its target unless another scores this many times more.", "除非另一目标的分值高出此倍数，否则保持当前目标。", "除非另一目標的分值高出此倍數，否則保持目前目標。", "別の目標の評価がこの倍数を超えない限り、今の目標を保ちます。", "다른 표적의 점수가 이 배수만큼 높지 않으면 현재 표적을 유지합니다.",
        "Mantiene su objetivo salvo que otro puntúe tantas veces más.", "Держит цель, пока другая не наберёт во столько раз больше.", "Mantém o alvo, a menos que outro pontue tantas vezes mais.", "Κρατά τον στόχο του εκτός αν άλλος βαθμολογείται τόσες φορές περισσότερο.",
        "Behält sein Ziel, außer ein anderes wertet so viel Mal höher.", "Il garde sa cible sauf si une autre score ce multiple de plus.", "Il garde sa cible sauf si une autre score ce multiple de plus.", "Trzyma cel, chyba że inny ma tyle razy wyższą ocenę.", "Тримає свою ціль, якщо інша не набирає в стільки разів більше.";
    fcs_split: "Second gun splits at", "第二门炮分火阈值", "第二門砲分火閾值", "2門目が分かれる割合", "두 번째 총 분산 기준",
        "El segundo cañón se separa en", "Второе орудие делит цели от", "A segunda arma divide em", "Το δεύτερο όπλο χωρίζει στο",
        "Zweite Waffe teilt ab", "La seconde arme se sépare à", "La seconde arme se sépare à", "Druga broń rozdziela przy", "Друга гармата ділить цілі від";
    fcs_split_help: "The second gun takes another target if it scores at least this share of the best one.", "若另一目标的分值达到最佳目标的此比例，第二门炮会攻击它。", "若另一目標的分值達到最佳目標的此比例，第二門砲會攻擊它。", "別の目標の評価が最良のこの割合以上なら、2門目はそれを狙います。", "다른 표적의 점수가 최고 표적의 이 비율 이상이면 두 번째 총이 그 표적을 맡습니다.",
        "El segundo cañón toma otro objetivo si puntúa al menos esta parte del mejor.", "Второе орудие берёт другую цель, если её оценка не меньше этой доли от лучшей.", "A segunda arma pega outro alvo se ele pontuar ao menos esta parte do melhor.", "Το δεύτερο όπλο παίρνει άλλον στόχο αν βαθμολογείται τουλάχιστον σε αυτό το μερίδιο του καλύτερου.",
        "Die zweite Waffe nimmt ein anderes Ziel, wenn es mindestens diesen Anteil des besten wertet.", "La seconde arme prend une autre cible si elle atteint au moins cette part du meilleur score.", "La seconde arme prend une autre cible si elle atteint au moins cette part du meilleur score.", "Druga broń bierze inny cel, jeśli ma co najmniej taką część oceny najlepszego.", "Друга гармата бере іншу ціль, якщо її оцінка не менша за цю частку найкращої.";
    fcs_flank: "Fires on a Destroyer within", "突击级射击角度", "突擊級射擊角度", "突撃級を撃つ角度", "돌격급 사격 각도",
        "Dispara a un Destroyer dentro de", "Огонь по Destroyer в пределах", "Atira num Destroyer dentro de", "Ρίχνει σε Destroyer εντός",
        "Feuert auf Destroyer innerhalb von", "Tire sur un Destroyer à moins de", "Tire sur un Destroyer à moins de", "Strzela do Destroyera w obrębie", "Вогонь по Destroyer у межах";
    fcs_flank_help: "A Destroyer-class is fired on only this far off its nose. 0 is never.", "只在突击级正面偏离此角度以内时射击。0 表示从不。", "只在突擊級正面偏離此角度以內時射擊。0 表示從不。", "突撃級は正面からこの角度の範囲でのみ撃ちます。0 は撃ちません。", "돌격급은 정면에서 이 각도 안에서만 쏩니다. 0이면 쏘지 않습니다.",
        "A un clase Destroyer solo se le dispara así de cerca de su morro. 0 es nunca.", "По Destroyer стреляют только в пределах этого угла от его носа. 0 — никогда.", "Um classe Destroyer só é alvejado a até isso do nariz dele. 0 é nunca.", "Σε κλάσης Destroyer ρίχνει μόνο τόσο κοντά στη μύτη του. 0 σημαίνει ποτέ.",
        "Auf einen Destroyer wird nur so weit abseits seiner Front gefeuert. 0 ist nie.", "On ne tire sur un Destroyer qu'à cet écart de son nez. 0 signifie jamais.", "On ne tire sur un Destroyer qu'à cet écart de son nez. 0 signifie jamais.", "Do Destroyera strzela tylko w takim odchyleniu od jego czoła. 0 to nigdy.", "По Destroyer стріляють лише в межах такого кута від його носа. 0 — ніколи.";
    fcs_close: "Close range", "近距离范围", "近距離範圍", "接近距離", "근접 거리",
        "Alcance cercano", "Ближняя дистанция", "Alcance curto", "Κοντινή απόσταση",
        "Nahbereich", "Courte portée", "Courte portée", "Bliski zasięg", "Ближня дистанція";
    fcs_close_help: "A Grappler- or Tank-class closing inside this range scores the close bonus.", "在此距离内逼近的要击级或战车级获得近距离加分。", "在此距離內逼近的要擊級或戰車級獲得近距離加分。", "この距離内で接近する要撃級と戦車級に接近ボーナスが付きます。", "이 거리 안에서 다가오는 요격급과 전차급은 근접 보너스를 받습니다.",
        "Un Grappler o Tank que se acerca dentro de este alcance suma la bonificación de cercanía.", "Grappler или Tank, сближающийся внутри этой дистанции, получает бонус близости.", "Um Grappler ou Tank que se aproxima dentro deste alcance ganha o bônus de proximidade.", "Ένας Grappler ή Tank που πλησιάζει εντός αυτής της απόστασης παίρνει το μπόνους εγγύτητας.",
        "Ein Grappler oder Tank, der sich in diesem Bereich nähert, erhält den Nahbonus.", "Un Grappler ou Tank qui approche à cette portée reçoit le bonus de proximité.", "Un Grappler ou Tank qui approche à cette portée reçoit le bonus de proximité.", "Grappler lub Tank zbliżający się na ten dystans dostaje premię za bliskość.", "Grappler чи Tank, що наближається в межах цієї дистанції, отримує бонус близькості.";
    fcs_close_bonus: "Close bonus", "近距离加分", "近距離加分", "接近ボーナス", "근접 보너스",
        "Bonificación de cercanía", "Бонус близости", "Bônus de proximidade", "Μπόνους εγγύτητας",
        "Nahbonus", "Bonus de proximité", "Bonus de proximité", "Premia za bliskość", "Бонус близькості";
    fcs_close_bonus_help: "Added to the score of a Grappler- or Tank-class closing inside the close range.", "加到近距离内逼近的要击级或战车级的分值上。", "加到近距離內逼近的要擊級或戰車級的分值上。", "接近距離内で迫る要撃級と戦車級の評価に加えます。", "근접 거리 안에서 다가오는 요격급과 전차급의 점수에 더합니다.",
        "Se suma a la puntuación de un Grappler o Tank que se acerca dentro del alcance cercano.", "Добавляется к оценке Grappler или Tank, сближающегося в ближней зоне.", "Somado à pontuação de um Grappler ou Tank que se aproxima no alcance curto.", "Προστίθεται στον βαθμό ενός Grappler ή Tank που πλησιάζει στην κοντινή απόσταση.",
        "Wird zur Wertung eines Grappler oder Tank im Nahbereich addiert.", "Ajouté au score d'un Grappler ou Tank qui approche à courte portée.", "Ajouté au score d'un Grappler ou Tank qui approche à courte portée.", "Dodawane do oceny Grapplera lub Tanka zbliżającego się na bliski zasięg.", "Додається до оцінки Grappler чи Tank, що наближається на ближню дистанцію.";
    fcs_charge: "Charging Laser bonus", "照射中光线级加分", "照射中光線級加分", "照射中の光線級ボーナス", "조사 중 광선급 보너스",
        "Bonificación por Laser cargando", "Бонус за заряжающийся Laser", "Bônus de Laser carregando", "Μπόνους φόρτισης Laser",
        "Bonus für ladenden Laser", "Bonus Laser en charge", "Bonus Laser en charge", "Premia za ładujący Laser", "Бонус за Laser, що заряджається";
    fcs_charge_help: "Added to the score of a Laser-class that is irradiating you.", "加到正在照射你的光线级的分值上。", "加到正在照射你的光線級的分值上。", "自機を照射している光線級の評価に加えます。", "자신을 조사 중인 광선급의 점수에 더합니다.",
        "Se suma a la puntuación de un clase Laser que te está irradiando.", "Добавляется к оценке Laser, который вас облучает.", "Somado à pontuação de um classe Laser que está irradiando você.", "Προστίθεται στον βαθμό ενός κλάσης Laser που σας ακτινοβολεί.",
        "Wird zur Wertung eines Lasers addiert, der dich bestrahlt.", "Ajouté au score d'un Laser qui vous irradie.", "Ajouté au score d'un Laser qui vous irradie.", "Dodawane do oceny Lasera, który cię naświetla.", "Додається до оцінки Laser, який вас опромінює.";
    fcs_ahead: "Ahead bias", "前方偏重", "前方偏重", "前方優先", "전방 우선",
        "Preferencia frontal", "Предпочтение целей впереди", "Preferência pela frente", "Προτίμηση εμπρός",
        "Frontvorzug", "Préférence vers l'avant", "Préférence vers l'avant", "Preferencja przodu", "Перевага цілям попереду";
    fcs_ahead_help: "At speed, a target ahead scores up to this share more and one behind this much less.", "高速时，前方目标的分值最多增加此比例，后方目标减少同样比例。", "高速時，前方目標的分值最多增加此比例，後方目標減少同樣比例。", "高速時、前方の目標は最大でこの割合だけ評価が上がり、後方は同じだけ下がります。", "고속일 때 전방 표적은 최대 이 비율만큼 점수가 오르고 후방 표적은 그만큼 내려갑니다.",
        "A velocidad, un objetivo delante puntúa hasta esta parte más y uno detrás mucho menos.", "На скорости цель впереди получает до этой доли больше, а позади — настолько же меньше.", "Em velocidade, um alvo à frente pontua até esta parte a mais e um atrás, o mesmo a menos.", "Με ταχύτητα, ένας στόχος μπροστά βαθμολογείται έως τόσο περισσότερο και ένας πίσω τόσο λιγότερο.",
        "Bei Tempo wertet ein Ziel voraus bis zu diesem Anteil höher und eines dahinter entsprechend niedriger.", "À vitesse élevée, une cible devant score jusqu'à cette part de plus et derrière d'autant moins.", "À vitesse élevée, une cible devant score jusqu'à cette part de plus et derrière d'autant moins.", "Przy prędkości cel z przodu dostaje do tyle więcej, a z tyłu o tyle mniej.", "На швидкості ціль попереду отримує до цієї частки більше, а позаду — настільки ж менше.";
    fcs_ahead_from: "Bias starts at", "偏重起始速度", "偏重起始速度", "優先の開始速度", "우선 시작 속도",
        "La preferencia empieza en", "Предпочтение с", "A preferência começa em", "Η προτίμηση αρχίζει στα",
        "Vorzug beginnt bei", "La préférence commence à", "La préférence commence à", "Preferencja od", "Перевага з";
    fcs_ahead_from_help: "The speed at which the ahead bias starts.", "开始偏重前方的速度。", "開始偏重前方的速度。", "前方優先が始まる速度です。", "전방 우선이 시작되는 속도입니다.",
        "La velocidad a la que empieza la preferencia frontal.", "Скорость, с которой начинается предпочтение целей впереди.", "A velocidade em que a preferência pela frente começa.", "Η ταχύτητα στην οποία αρχίζει η προτίμηση εμπρός.",
        "Das Tempo, ab dem der Frontvorzug beginnt.", "La vitesse à laquelle la préférence vers l'avant commence.", "La vitesse à laquelle la préférence vers l'avant commence.", "Prędkość, od której zaczyna się preferencja przodu.", "Швидкість, з якої починається перевага цілям попереду.";
    fcs_ahead_full: "Bias full at", "偏重最大速度", "偏重最大速度", "優先が最大の速度", "우선 최대 속도",
        "Preferencia plena en", "Полное предпочтение с", "Preferência plena em", "Πλήρης προτίμηση στα",
        "Voller Vorzug bei", "Préférence complète à", "Préférence complète à", "Pełna preferencja od", "Повна перевага з";
    fcs_ahead_full_help: "The speed at which the ahead bias is in full.", "前方偏重达到最大的速度。", "前方偏重達到最大的速度。", "前方優先が最大になる速度です。", "전방 우선이 최대가 되는 속도입니다.",
        "La velocidad a la que la preferencia frontal es plena.", "Скорость, при которой предпочтение действует полностью.", "A velocidade em que a preferência pela frente é total.", "Η ταχύτητα στην οποία η προτίμηση εμπρός ισχύει πλήρως.",
        "Das Tempo, bei dem der Frontvorzug voll wirkt.", "La vitesse à laquelle la préférence vers l'avant est complète.", "La vitesse à laquelle la préférence vers l'avant est complète.", "Prędkość, przy której preferencja przodu działa w pełni.", "Швидкість, за якої перевага діє повністю.";
    add_mounts: "Add mounts to a machine…", "为机体添加安装点…", "為機體新增安裝點…", "機体にマウントを追加…", "기체에 마운트 추가…",
        "Añadir monturas a una máquina…", "Добавить крепления машине…", "Adicionar suportes a uma máquina…", "Προσθήκη βάσεων σε μηχάνημα…",
        "Halterungen zu einer Maschine hinzufügen…", "Ajouter des attaches à une machine…", "Ajouter des attaches à une machine…", "Dodaj mocowania do maszyny…", "Додати кріплення машині…";
    body_skeleton_unreadable: "the kit's F-4 skeleton could not be read", "无法读取工具包中的 F-4 骨架", "無法讀取工具包中的 F-4 骨架", "キットの F-4 の骨格を読み込めませんでした", "키트의 F-4 골격을 읽을 수 없습니다",
        "no se pudo leer el esqueleto del F-4 del kit", "не удалось прочитать скелет F-4 из набора", "não foi possível ler o esqueleto do F-4 do kit", "δεν ήταν δυνατή η ανάγνωση του σκελετού του F-4 από το kit",
        "das F-4-Skelett des Kits konnte nicht gelesen werden", "impossible de lire le squelette du F-4 du kit", "impossible de lire le squelette du F-4 du kit", "nie udało się odczytać szkieletu F-4 z zestawu", "не вдалося прочитати скелет F-4 з набору";
    drag_card: "Drag", "阻力", "阻力", "抗力", "항력",
        "Resistencia", "Сопротивление", "Arrasto", "Οπισθέλκουσα",
        "Luftwiderstand", "Traînée", "Traînée", "Opór", "Опір";
    same_sides: "Same both sides", "左右相同", "左右相同", "左右同じ", "좌우 동일",
        "Igual en ambos lados", "Одинаково с обеих сторон", "Igual dos dois lados", "Ίδιες και στις δύο πλευρές",
        "Beide Seiten gleich", "Identique des deux côtés", "Identique des deux côtés", "Tak samo po obu stronach", "Однаково з обох боків";
    separate_sides: "Separate", "分别设置", "分別設定", "左右別々", "좌우 개별",
        "Separados", "Раздельно", "Separados", "Ξεχωριστές",
        "Getrennt", "Séparés", "Séparés", "Osobno", "Окремо";
    armour_torso: "Torso", "躯干", "軀幹", "胴体", "동체",
        "Torso", "Торс", "Torso", "Κορμός",
        "Torso", "Torse", "Torse", "Tułów", "Торс";
    armour_head: "Head", "头部", "頭部", "頭部", "머리",
        "Cabeza", "Голова", "Cabeça", "Κεφάλι",
        "Kopf", "Tête", "Tête", "Głowa", "Голова";
    armour_back: "Back plate", "背部装甲板", "背部裝甲板", "背部装甲板", "후면 장갑판",
        "Placa trasera", "Задняя плита", "Placa das costas", "Πίσω πλάκα",
        "Rückenplatte", "Plaque dorsale", "Plaque dorsale", "Płyta grzbietowa", "Задня плита";
    armour_arms: "Arms", "双臂", "雙臂", "両腕", "양팔",
        "Brazos", "Руки", "Braços", "Βραχίονες",
        "Arme", "Bras", "Bras", "Ramiona", "Руки";
    armour_l_arm: "Left arm", "左臂", "左臂", "左腕", "왼팔",
        "Brazo izquierdo", "Левая рука", "Braço esquerdo", "Αριστερός βραχίονας",
        "Linker Arm", "Bras gauche", "Bras gauche", "Lewe ramię", "Ліва рука";
    armour_r_arm: "Right arm", "右臂", "右臂", "右腕", "오른팔",
        "Brazo derecho", "Правая рука", "Braço direito", "Δεξιός βραχίονας",
        "Rechter Arm", "Bras droit", "Bras droit", "Prawe ramię", "Права рука";
    armour_legs: "Legs", "双腿", "雙腿", "両脚", "양다리",
        "Patas", "Ноги", "Pernas", "Πόδια",
        "Beine", "Pattes", "Pattes", "Nogi", "Ноги";
    armour_l_leg: "Left leg", "左腿", "左腿", "左脚", "왼다리",
        "Pierna izquierda", "Левая нога", "Perna esquerda", "Αριστερό πόδι",
        "Linkes Bein", "Jambe gauche", "Jambe gauche", "Lewa noga", "Ліва нога";
    armour_r_leg: "Right leg", "右腿", "右腿", "右脚", "오른다리",
        "Pierna derecha", "Правая нога", "Perna direita", "Δεξί πόδι",
        "Rechtes Bein", "Jambe droite", "Jambe droite", "Prawa noga", "Права нога";
    armour_jumps: "Jump units", "跳跃单元", "跳躍單元", "跳躍ユニット", "도약 유닛",
        "Unidades de salto", "Прыжковые блоки", "Unidades de salto", "Μονάδες άλματος",
        "Sprungeinheiten", "Unités de saut", "Unités de saut", "Zespoły skokowe", "Стрибкові блоки";
    armour_l_jump: "Left jump unit", "左跳跃单元", "左跳躍單元", "左跳躍ユニット", "왼쪽 도약 유닛",
        "Unidad de salto izquierda", "Левый прыжковый блок", "Unidade de salto esquerda", "Αριστερή μονάδα άλματος",
        "Linke Sprungeinheit", "Unité de saut gauche", "Unité de saut gauche", "Lewy zespół skokowy", "Лівий стрибковий блок";
    armour_r_jump: "Right jump unit", "右跳跃单元", "右跳躍單元", "右跳躍ユニット", "오른쪽 도약 유닛",
        "Unidad de salto derecha", "Правый прыжковый блок", "Unidade de salto direita", "Δεξιά μονάδα άλματος",
        "Rechte Sprungeinheit", "Unité de saut droite", "Unité de saut droite", "Prawy zespół skokowy", "Правий стрибковий блок";
    armour_pintles: "Pylon mounts", "挂架基座", "掛架基座", "パイロン基部", "파일런 마운트",
        "Monturas de pilón", "Крепления пилонов", "Suportes de pilone", "Βάσεις πυλώνων",
        "Pylonhalterungen", "Attaches de pylône", "Attaches de pylône", "Mocowania pylonów", "Кріплення пілонів";
    armour_l_pintle: "Left pylon mount", "左挂架基座", "左掛架基座", "左パイロン基部", "왼쪽 파일런 마운트",
        "Montura de pilón izquierda", "Левое крепление пилона", "Suporte de pilone esquerdo", "Αριστερή βάση πυλώνα",
        "Linke Pylonhalterung", "Attache de pylône gauche", "Attache de pylône gauche", "Lewe mocowanie pylonu", "Ліве кріплення пілона";
    armour_r_pintle: "Right pylon mount", "右挂架基座", "右掛架基座", "右パイロン基部", "오른쪽 파일런 마운트",
        "Montura de pilón derecha", "Правое крепление пилона", "Suporte de pilone direito", "Δεξιά βάση πυλώνα",
        "Rechte Pylonhalterung", "Attache de pylône droite", "Attache de pylône droite", "Prawe mocowanie pylonu", "Праве кріплення пілона";
    move_on_foot: "On foot", "步行", "步行", "歩行", "보행",
        "A pie", "Пешком", "A pé", "Πεζή",
        "Zu Fuß", "À pied", "À pied", "Pieszo", "Пішки";
    move_skim: "Skim", "贴地滑行", "貼地滑行", "地表滑走", "지면 활주",
        "Rasante", "Скольжение", "Deslize", "Ολίσθηση",
        "Gleiten", "Glisse", "Glisse", "Ślizg", "Ковзання";
    move_jump_mode: "Jump mode", "跳跃模式", "跳躍模式", "ジャンプモード", "점프 모드",
        "Modo salto", "Режим прыжка", "Modo salto", "Λειτουργία άλματος",
        "Sprungmodus", "Mode saut", "Mode saut", "Tryb skoku", "Режим стрибка";
    move_noe: "NOE", "NOE", "NOE", "NOE", "NOE",
        "NOE", "NOE", "NOE", "NOE",
        "NOE", "NOE", "NOE", "NOE", "NOE";
    move_dash_heat: "Dash and heat", "冲刺与热量", "衝刺與熱量", "ダッシュと熱", "대시와 열",
        "Dash y calor", "Рывок и нагрев", "Dash e calor", "Dash και θερμότητα",
        "Dash und Hitze", "Dash et chaleur", "Dash et chaleur", "Zryw i ciepło", "Ривок і нагрів";
    walk_speed: "Walk speed", "步行速度", "步行速度", "歩行速度", "걷기 속도",
        "Velocidad al caminar", "Скорость ходьбы", "Velocidade de caminhada", "Ταχύτητα βάδισης",
        "Gehtempo", "Vitesse de marche", "Vitesse de marche", "Prędkość chodu", "Швидкість ходьби";
    run_speed: "Run speed", "奔跑速度", "奔跑速度", "走行速度", "달리기 속도",
        "Velocidad al correr", "Скорость бега", "Velocidade de corrida", "Ταχύτητα τρεξίματος",
        "Lauftempo", "Vitesse de course", "Vitesse de course", "Prędkość biegu", "Швидкість бігу";
    ground_accel: "Acceleration", "加速", "加速", "加速", "가속",
        "Aceleración", "Ускорение", "Aceleração", "Επιτάχυνση",
        "Beschleunigung", "Accélération", "Accélération", "Przyspieszenie", "Прискорення";
    turn: "Turn", "转向", "轉向", "旋回", "선회",
        "Giro", "Поворот", "Giro", "Στροφή",
        "Drehung", "Rotation", "Rotation", "Skręt", "Поворот";
    jump: "Jump", "跳跃", "跳躍", "ジャンプ", "점프",
        "Salto", "Прыжок", "Pulo", "Άλμα",
        "Sprung", "Saut", "Saut", "Skok", "Стрибок";
    hop: "Sidestep hop", "侧向跳步", "側向跳步", "サイドステップ", "사이드스텝",
        "Salto lateral", "Боковой подскок", "Pulo lateral", "Πλάγιο πήδημα",
        "Seitsprung", "Bond latéral", "Bond latéral", "Uskok w bok", "Боковий відскік";
    skim_speed: "Skim speed", "滑行速度", "滑行速度", "滑走速度", "활주 속도",
        "Velocidad rasante", "Скорость скольжения", "Velocidade de deslize", "Ταχύτητα ολίσθησης",
        "Gleittempo", "Vitesse de glisse", "Vitesse de glisse", "Prędkość ślizgu", "Швидкість ковзання";
    skim_accel: "Skim acceleration", "滑行加速", "滑行加速", "滑走加速", "활주 가속",
        "Aceleración rasante", "Ускорение скольжения", "Aceleração de deslize", "Επιτάχυνση ολίσθησης",
        "Gleitbeschleunigung", "Accélération de glisse", "Accélération de glisse", "Przyspieszenie ślizgu", "Прискорення ковзання";
    hover_speed: "Speed", "速度", "速度", "速度", "속도",
        "Velocidad", "Скорость", "Velocidade", "Ταχύτητα",
        "Tempo", "Vitesse", "Vitesse", "Prędkość", "Швидкість";
    hover_top: "Speed with Shift", "按住 Shift 速度", "按住 Shift 速度", "Shift時の速度", "Shift 속도",
        "Velocidad con Shift", "Скорость с Shift", "Velocidade com Shift", "Ταχύτητα με Shift",
        "Tempo mit Shift", "Vitesse avec Shift", "Vitesse avec Shift", "Prędkość z Shift", "Швидкість із Shift";
    hover_accel: "Acceleration", "加速", "加速", "加速", "가속",
        "Aceleración", "Ускорение", "Aceleração", "Επιτάχυνση",
        "Beschleunigung", "Accélération", "Accélération", "Przyspieszenie", "Прискорення";
    hover_boost: "Shift push", "Shift 推力", "Shift 推力", "Shiftの推力", "Shift 추진력",
        "Empuje con Shift", "Тяга Shift", "Impulso do Shift", "Ώθηση Shift",
        "Shift-Schub", "Poussée Shift", "Poussée Shift", "Pchnięcie Shift", "Поштовх Shift";
    hover_brake: "Brake", "制动", "制動", "ブレーキ", "제동",
        "Freno", "Тормоз", "Freio", "Φρένο",
        "Bremse", "Frein", "Frein", "Hamulec", "Гальмо";
    climb: "Climb", "爬升", "爬升", "上昇", "상승",
        "Ascenso", "Набор высоты", "Subida", "Άνοδος",
        "Steigen", "Montée", "Montée", "Wznoszenie", "Набір висоти";
    jink: "Jet jink", "喷射急闪", "噴射急閃", "噴射回避", "분사 회피",
        "Quiebro con jets", "Реактивный рывок в сторону", "Guinada a jato", "Ελιγμός με προωθητές",
        "Jet-Haken", "Crochet au réacteur", "Crochet au réacteur", "Odskok na silnikach", "Реактивний ривок убік";
    noe_speed: "Top speed", "最高速度", "最高速度", "最高速度", "최고 속도",
        "Velocidad máxima", "Максимальная скорость", "Velocidade máxima", "Μέγιστη ταχύτητα",
        "Höchstgeschwindigkeit", "Vitesse maximale", "Vitesse maximale", "Prędkość maksymalna", "Максимальна швидкість";
    noe_accel: "Thrust", "推力", "推力", "推力", "추력",
        "Empuje", "Тяга", "Empuxo", "Ώση",
        "Schub", "Poussée", "Poussée", "Ciąg", "Тяга";
    noe_turn: "Turn", "转向", "轉向", "旋回", "선회",
        "Giro", "Поворот", "Giro", "Στροφή",
        "Drehung", "Rotation", "Rotation", "Skręt", "Поворот";
    noe_carve: "Path follows nose", "航迹跟随机首", "航跡跟隨機首", "機首への追従", "기수 추종",
        "La trayectoria sigue al morro", "Траектория следует за носом", "A trajetória segue o nariz", "Η πορεία ακολουθεί τη μύτη",
        "Flugbahn folgt der Nase", "La trajectoire suit le nez", "La trajectoire suit le nez", "Tor podąża za nosem", "Траєкторія йде за носом";
    noe_strafe: "Strafe", "横移", "橫移", "横移動", "좌우 이동",
        "Desplazamiento lateral", "Стрейф", "Deslocamento lateral", "Πλάγια κίνηση",
        "Seitwärtsbewegung", "Déplacement latéral", "Déplacement latéral", "Ruch boczny", "Стрейф";
    noe_brake: "Brake", "制动", "制動", "ブレーキ", "제동",
        "Freno", "Тормоз", "Freio", "Φρένο",
        "Bremse", "Frein", "Frein", "Hamulec", "Гальмо";
    roll_rate: "Roll", "滚转", "滾轉", "ロール", "롤",
        "Alabeo", "Крен", "Rolagem", "Περιστροφή",
        "Rollen", "Roulis", "Roulis", "Przechył", "Крен";
    dash: "Dash reach", "冲刺距离", "衝刺距離", "ダッシュ距離", "대시 거리",
        "Alcance del dash", "Дальность рывка", "Alcance do dash", "Εμβέλεια dash",
        "Dash-Reichweite", "Portée du dash", "Portée du dash", "Zasięg zrywu", "Дальність ривка";
    dash_heat: "Dash heat", "冲刺热量", "衝刺熱量", "ダッシュの発熱", "대시 발열",
        "Calor del dash", "Нагрев от рывка", "Calor do dash", "Θερμότητα dash",
        "Dash-Hitze", "Chaleur du dash", "Chaleur du dash", "Ciepło zrywu", "Нагрів від ривка";
    burn: "Propellant use", "推进剂消耗", "推進劑消耗", "推進剤消費", "추진제 소모",
        "Consumo de propelente", "Расход топлива", "Consumo de propelente", "Κατανάλωση καυσίμου",
        "Treibstoffverbrauch", "Consommation de propergol", "Consommation de propergol", "Zużycie paliwa", "Витрата палива";
    heat: "Boost heating", "加力升温", "加力升溫", "ブーストの加熱", "부스트 가열",
        "Calentamiento del boost", "Нагрев от ускорителя", "Aquecimento do boost", "Θέρμανση boost",
        "Boost-Erhitzung", "Échauffement du boost", "Échauffement du boost", "Nagrzewanie dopalacza", "Нагрів від прискорювача";
    cool: "Cooling", "冷却", "冷卻", "冷却", "냉각",
        "Refrigeración", "Охлаждение", "Resfriamento", "Ψύξη",
        "Kühlung", "Refroidissement", "Refroidissement", "Chłodzenie", "Охолодження";
    drag_fwd: "Drag, nose first", "机首向前阻力", "機首向前阻力", "前進時の抗力", "전진 항력",
        "Resistencia, de morro", "Сопротивление носом вперёд", "Arrasto, de nariz", "Οπισθέλκουσα, με τη μύτη",
        "Widerstand, Nase voran", "Traînée, nez en avant", "Traînée, nez en avant", "Opór, nosem do przodu", "Опір носом уперед";
    drag_side: "Drag, sideways slide", "侧滑阻力", "側滑阻力", "横滑りの抗力", "옆미끄럼 항력",
        "Resistencia, deslizando de lado", "Сопротивление при боковом скольжении", "Arrasto, derrapando de lado", "Οπισθέλκουσα, πλάγια ολίσθηση",
        "Widerstand, seitliches Rutschen", "Traînée, glissade latérale", "Traînée, glissade latérale", "Opór, ślizg bokiem", "Опір при боковому ковзанні";
    drag_trial_note: "Drag works only with AIR DRAG (TRIAL) on in the game.", "阻力仅在游戏中开启 AIR DRAG (TRIAL) 时生效。", "阻力僅在遊戲中開啟 AIR DRAG (TRIAL) 時生效。", "抗力はゲームで AIR DRAG (TRIAL) をオンにしたときだけ働きます。", "항력은 게임에서 AIR DRAG (TRIAL)을 켰을 때만 적용됩니다.",
        "La resistencia solo funciona con AIR DRAG (TRIAL) activado en el juego.", "Сопротивление действует только при включённом в игре AIR DRAG (TRIAL).", "O arrasto só funciona com AIR DRAG (TRIAL) ligado no jogo.", "Η οπισθέλκουσα λειτουργεί μόνο με το AIR DRAG (TRIAL) ενεργό στο παιχνίδι.",
        "Luftwiderstand wirkt nur mit aktiviertem AIR DRAG (TRIAL) im Spiel.", "La traînée n'agit qu'avec AIR DRAG (TRIAL) activé dans le jeu.", "La traînée n'agit qu'avec AIR DRAG (TRIAL) activé dans le jeu.", "Opór działa tylko z włączonym w grze AIR DRAG (TRIAL).", "Опір діє лише з увімкненим у грі AIR DRAG (TRIAL).";
    rack_drag_note: "The game doesn't count a rack's drag yet.", "游戏目前尚未计算挂架的阻力。", "遊戲目前尚未計算掛架的阻力。", "ゲームはラックの空気抵抗をまだ計算しません。", "게임은 아직 랙의 공기 저항을 계산하지 않습니다.",
        "El juego aún no cuenta la resistencia de un contenedor.", "Игра пока не учитывает сопротивление пусковой.", "O jogo ainda não conta o arrasto de um lançador.", "Το παιχνίδι δεν υπολογίζει ακόμη την οπισθέλκουσα μιας βάσης.",
        "Den Luftwiderstand eines Gestells berücksichtigt das Spiel noch nicht.", "Le jeu ne compte pas encore la traînée d'un rack.", "Le jeu ne compte pas encore la traînée d'un rack.", "Gra nie liczy jeszcze oporu zasobnika.", "Гра поки не враховує опір пускової.";
    no_kit_drag: "The kit has no file for this machine, so the game's own drag for it is unknown.", "工具包中没有此机体的文件，因此无法得知游戏为它设定的阻力。", "工具包中沒有此機體的檔案，因此無法得知遊戲為它設定的阻力。", "キットにこの機体のファイルがないため、ゲーム側の抗力は不明です。", "키트에 이 기체의 파일이 없어 게임의 항력 값은 알 수 없습니다.",
        "El kit no tiene archivo para esta máquina, así que se desconoce la resistencia que le da el juego.", "В наборе нет файла для этой машины, поэтому её сопротивление в игре неизвестно.", "O kit não tem arquivo para esta máquina, então o arrasto dela no jogo é desconhecido.", "Το kit δεν έχει αρχείο για αυτό το μηχάνημα, οπότε η οπισθέλκουσα του παιχνιδιού είναι άγνωστη.",
        "Das Kit hat keine Datei für diese Maschine, ihr Luftwiderstand im Spiel ist daher unbekannt.", "Le kit n'a pas de fichier pour cette machine, sa traînée dans le jeu est donc inconnue.", "Le kit n'a pas de fichier pour cette machine, sa traînée dans le jeu est donc inconnue.", "Zestaw nie ma pliku dla tej maszyny, więc jej opór w grze jest nieznany.", "У наборі немає файлу для цієї машини, тому її опір у грі невідомий.";
    players_only: "Only players' machines use these values. AI wingmen keep the standard ones.", "只有玩家的机体使用这些数值。AI 僚机保持标准值。", "只有玩家的機體使用這些數值。AI 僚機維持標準值。", "これらの値を使うのはプレイヤーの機体だけです。AI僚機は標準値のままです。", "이 값은 플레이어의 기체에만 적용됩니다. AI 윙맨은 표준값을 유지합니다.",
        "Solo las máquinas de los jugadores usan estos valores. Los compañeros de IA mantienen los normales.", "Эти значения используют только машины игроков. Ведомые под управлением ИИ сохраняют стандартные.", "Só as máquinas dos jogadores usam estes valores. Os alas da IA mantêm os padrões.", "Μόνο τα μηχανήματα των παικτών χρησιμοποιούν αυτές τις τιμές. Οι συμπτεριτές της AI κρατούν τις τυπικές.",
        "Nur Spielermaschinen nutzen diese Werte. KI-Flügelmänner behalten die normalen.", "Seules les machines des joueurs utilisent ces valeurs. Les ailiers IA gardent les valeurs standard.", "Seules les machines des joueurs utilisent ces valeurs. Les ailiers IA gardent les valeurs standard.", "Tych wartości używają tylko maszyny graczy. Skrzydłowi SI zachowują standardowe.", "Ці значення використовують лише машини гравців. Ведені під керуванням ШІ зберігають стандартні.";
    add_machines: "Machines", "机体", "機體", "機体", "기체",
        "Máquinas", "Машины", "Máquinas", "Μηχανήματα",
        "Maschinen", "Machines", "Machines", "Maszyny", "Машини";
    // Export.
    your_data: "YOUR DATA", "你的数据", "你的資料", "あなたのデータ", "내 데이터",
        "TUS DATOS", "ВАШИ ДАННЫЕ", "SEUS DADOS", "ΤΑ ΔΕΔΟΜΕΝΑ ΣΑΣ",
        "DEINE DATEN", "VOS DONNÉES", "VOS DONNÉES", "TWOJE DANE", "ВАШІ ДАНІ";
    export_all: "Export all data…", "导出所有数据…", "匯出所有資料…", "すべてのデータを書き出す…", "모든 데이터 내보내기…",
        "Exportar todos los datos…", "Экспортировать все данные…", "Exportar todos os dados…", "Εξαγωγή όλων των δεδομένων…",
        "Alle Daten exportieren…", "Exporter toutes les données…", "Exporter toutes les données…", "Eksportuj wszystkie dane…", "Експортувати всі дані…";
    export_note: "Writes your mods, pilots, translations, music, decals, profiles and settings into one zip file.", "将模组、驾驶员、翻译、音乐、贴花、配置档和设置写入一个 zip 文件。", "將模組、駕駛員、翻譯、音樂、貼花、設定檔與設定寫入一個 zip 檔案。", "MOD、パイロット、翻訳、音楽、デカール、プロファイル、設定を 1 つの zip ファイルに書き出します。", "모드, 파일럿, 번역, 음악, 데칼, 프로필, 설정을 하나의 zip 파일로 저장합니다.",
        "Guarda tus mods, pilotos, traducciones, música, calcomanías, perfiles y ajustes en un solo archivo zip.", "Записывает моды, пилотов, переводы, музыку, декали, профили и настройки в один zip-файл.", "Grava seus mods, pilotos, traduções, músicas, decalques, perfis e configurações em um único arquivo zip.", "Γράφει τα mod, τους πιλότους, τις μεταφράσεις, τη μουσική, τα decal, τα προφίλ και τις ρυθμίσεις σας σε ένα αρχείο zip.",
        "Schreibt deine Mods, Piloten, Übersetzungen, Musik, Abziehbilder, Profile und Einstellungen in eine zip-Datei.", "Enregistre vos mods, pilotes, traductions, musiques, décalcomanies, profils et paramètres dans un seul fichier zip.", "Enregistre vos mods, pilotes, traductions, musiques, décalcomanies, profils et paramètres dans un seul fichier zip.", "Zapisuje twoje mody, pilotów, tłumaczenia, muzykę, kalkomanie, profile i ustawienia w jednym pliku zip.", "Записує моди, пілотів, переклади, музику, декалі, профілі та налаштування в один zip-файл.";
    exporting: "Exporting", "正在导出", "正在匯出", "書き出し中", "내보내는 중",
        "Exportando", "Экспорт", "Exportando", "Γίνεται εξαγωγή",
        "Wird exportiert", "Exportation en cours", "Exportation en cours", "Eksportowanie", "Експорт";
    export_finished: "Export finished", "导出完成", "匯出完成", "書き出しが完了しました", "내보내기 완료",
        "Exportación terminada", "Экспорт завершён", "Exportação concluída", "Η εξαγωγή ολοκληρώθηκε",
        "Export abgeschlossen", "Exportation terminée", "Exportation terminée", "Eksport zakończony", "Експорт завершено";
    show_in_folder: "Show in folder", "在文件夹中显示", "在資料夾中顯示", "フォルダーで表示", "폴더에서 보기",
        "Mostrar en la carpeta", "Показать в папке", "Mostrar na pasta", "Εμφάνιση στον φάκελο",
        "Im Ordner anzeigen", "Afficher dans le dossier", "Afficher dans le dossier", "Pokaż w folderze", "Показати в теці";
    export_left_out: "Not recognized, so not included:", "无法识别，因此未包含：", "無法辨識，因此未包含：", "認識できないため含まれていません：", "인식할 수 없어 포함하지 않음:",
        "No reconocido, así que no se incluyó:", "Не распознано и поэтому не включено:", "Não reconhecido, portanto não incluído:", "Δεν αναγνωρίστηκαν, οπότε δεν συμπεριλήφθηκαν:",
        "Nicht erkannt und daher nicht enthalten:", "Non reconnu, donc non inclus :", "Non reconnu, donc non inclus :", "Nierozpoznane, więc pominięte:", "Не розпізнано, тому не включено:";
    export_cancelled: "Export cancelled.", "已取消导出。", "已取消匯出。", "書き出しをキャンセルしました。", "내보내기를 취소했습니다.",
        "Exportación cancelada.", "Экспорт отменён.", "Exportação cancelada.", "Η εξαγωγή ακυρώθηκε.",
        "Export abgebrochen.", "Exportation annulée.", "Exportation annulée.", "Eksport anulowany.", "Експорт скасовано.";
    export_mods: "Mods", "模组", "模組", "MOD", "모드",
        "Mods", "Моды", "Mods", "Mod",
        "Mods", "Mods", "Mods", "Mody", "Моди";
    export_pilots: "Pilots", "驾驶员", "駕駛員", "パイロット", "파일럿",
        "Pilotos", "Пилоты", "Pilotos", "Πιλότοι",
        "Piloten", "Pilotes", "Pilotes", "Piloci", "Пілоти";
    export_user_files: "User files", "用户文件", "使用者檔案", "ユーザーファイル", "사용자 파일",
        "Archivos de usuario", "Пользовательские файлы", "Arquivos do usuário", "Αρχεία χρήστη",
        "Benutzerdateien", "Fichiers utilisateur", "Fichiers utilisateur", "Pliki użytkownika", "Файли користувача";
    export_edit_backups: "Mod Editor backups", "模组编辑器备份", "模組編輯器備份", "MODエディターのバックアップ", "모드 편집기 백업",
        "Copias del editor de mods", "Копии редактора модов", "Backups do editor de mods", "Αντίγραφα του επεξεργαστή mod",
        "Sicherungen des Mod-Editors", "Sauvegardes de l'éditeur de mods", "Sauvegardes de l'éditeur de mods", "Kopie z edytora modów", "Копії редактора модів";
    export_unread: "Could not export: your settings, profiles or dates added could not be read.", "无法导出：无法读取设置、配置档或添加日期。", "無法匯出：無法讀取設定、設定檔或新增日期。", "書き出せません：設定、プロファイル、または追加日を読み込めませんでした。", "내보낼 수 없습니다: 설정, 프로필 또는 추가 날짜를 읽지 못했습니다.",
        "No se pudo exportar: no se pudieron leer los ajustes, los perfiles o las fechas de alta.", "Не удалось экспортировать: не прочитаны настройки, профили или даты добавления.", "Não foi possível exportar: não foi possível ler as configurações, os perfis ou as datas de adição.", "Αδύνατη η εξαγωγή: δεν διαβάστηκαν οι ρυθμίσεις, τα προφίλ ή οι ημερομηνίες προσθήκης.",
        "Export nicht möglich: Einstellungen, Profile oder Hinzufügedaten konnten nicht gelesen werden.", "Exportation impossible : les paramètres, les profils ou les dates d'ajout sont illisibles.", "Exportation impossible : les paramètres, les profils ou les dates d'ajout sont illisibles.", "Nie można wyeksportować: nie udało się odczytać ustawień, profili lub dat dodania.", "Не вдалося експортувати: не прочитано налаштування, профілі або дати додавання.";
    // Delete all data.
    delete_all_button: "Delete all data…", "删除所有数据…", "刪除所有資料…", "すべてのデータを削除…", "모든 데이터 삭제…",
        "Eliminar todos los datos…", "Удалить все данные…", "Excluir todos os dados…", "Διαγραφή όλων των δεδομένων…",
        "Alle Daten löschen…", "Supprimer toutes les données…", "Supprimer toutes les données…", "Usuń wszystkie dane…", "Видалити всі дані…";
    delete_all_title: "Delete all data", "删除所有数据", "刪除所有資料", "すべてのデータを削除", "모든 데이터 삭제",
        "Eliminar todos los datos", "Удаление всех данных", "Excluir todos os dados", "Διαγραφή όλων των δεδομένων",
        "Alle Daten löschen", "Supprimer toutes les données", "Supprimer toutes les données", "Usuwanie wszystkich danych", "Видалення всіх даних";
    delete_level_game: "Remove from the game", "从游戏中移除", "從遊戲中移除", "ゲームから取り除く", "게임에서 제거",
        "Quitar del juego", "Убрать из игры", "Remover do jogo", "Αφαίρεση από το παιχνίδι",
        "Aus dem Spiel entfernen", "Retirer du jeu", "Retirer du jeu", "Usuń z gry", "Прибрати з гри";
    delete_level_game_note: "Takes out every link and copy the manager made. Your library is kept.", "移除管理器创建的所有链接和副本。你的库会保留。", "移除管理器建立的所有連結和副本。你的資料庫會保留。", "マネージャーが作成したリンクとコピーをすべて取り除きます。ライブラリは残ります。", "매니저가 만든 모든 링크와 복사본을 제거합니다. 라이브러리는 유지됩니다.",
        "Quita todos los enlaces y copias que creó el gestor. Tu biblioteca se conserva.", "Удаляет все ссылки и копии, созданные менеджером. Библиотека сохраняется.", "Tira todos os links e cópias que o gerenciador criou. Sua biblioteca é mantida.", "Αφαιρεί κάθε σύνδεσμο και αντίγραφο που έφτιαξε ο διαχειριστής. Η βιβλιοθήκη σας διατηρείται.",
        "Entfernt alle Verknüpfungen und Kopien, die der Manager angelegt hat. Deine Bibliothek bleibt erhalten.", "Retire tous les liens et copies créés par le gestionnaire. Votre bibliothèque est conservée.", "Retire tous les liens et copies créés par le gestionnaire. Votre bibliothèque est conservée.", "Usuwa wszystkie dowiązania i kopie utworzone przez menedżera. Biblioteka zostaje.", "Прибирає всі посилання та копії, створені менеджером. Бібліотека залишається.";
    delete_level_all: "Also delete the library and settings", "同时删除库和设置", "同時刪除資料庫和設定", "ライブラリと設定も削除する", "라이브러리와 설정도 삭제",
        "Eliminar también la biblioteca y los ajustes", "Также удалить библиотеку и настройки", "Excluir também a biblioteca e as configurações", "Διαγραφή και της βιβλιοθήκης και των ρυθμίσεων",
        "Auch Bibliothek und Einstellungen löschen", "Supprimer aussi la bibliothèque et les paramètres", "Supprimer aussi la bibliothèque et les paramètres", "Usuń też bibliotekę i ustawienia", "Також видалити бібліотеку та налаштування";
    delete_level_all_note: "Permanent. Nothing goes to the Recycle Bin.", "永久删除。不会移到回收站。", "永久刪除。不會移到資源回收筒。", "完全に削除されます。ごみ箱には移されません。", "영구 삭제됩니다. 휴지통으로 이동하지 않습니다.",
        "Permanente. Nada va a la Papelera de reciclaje.", "Навсегда. Ничего не попадёт в корзину.", "Permanente. Nada vai para a Lixeira.", "Οριστικό. Τίποτα δεν πηγαίνει στον Κάδο Ανακύκλωσης.",
        "Endgültig. Nichts landet im Papierkorb.", "Définitif. Rien ne va dans la corbeille.", "Définitif. Rien ne va à la corbeille.", "Trwale. Nic nie trafia do Kosza.", "Назавжди. Ніщо не потрапляє до кошика.";
    delete_will_remove: "Will be removed from the game", "将从游戏中移除", "將從遊戲中移除", "ゲームから取り除かれるもの", "게임에서 제거될 항목",
        "Se quitará del juego", "Будет убрано из игры", "Será removido do jogo", "Θα αφαιρεθούν από το παιχνίδι",
        "Wird aus dem Spiel entfernt", "Sera retiré du jeu", "Sera retiré du jeu", "Zostanie usunięte z gry", "Буде прибрано з гри";
    delete_cannot_undo: "This cannot be undone.", "此操作无法撤销。", "此操作無法復原。", "この操作は元に戻せません。", "이 작업은 되돌릴 수 없습니다.",
        "Esto no se puede deshacer.", "Это действие нельзя отменить.", "Isto não pode ser desfeito.", "Αυτό δεν αναιρείται.",
        "Das kann nicht rückgängig gemacht werden.", "Cette action est irréversible.", "Cette action est irréversible.", "Tego nie można cofnąć.", "Цю дію не можна скасувати.";
    delete_will_delete: "Will be deleted", "将删除", "將刪除", "削除されるもの", "삭제될 항목",
        "Se eliminará", "Будет удалено", "Será excluído", "Θα διαγραφούν",
        "Wird gelöscht", "Sera supprimé", "Sera supprimé", "Zostanie usunięte", "Буде видалено";
    delete_links_row: "Links in the game", "游戏中的链接", "遊戲中的連結", "ゲーム内のリンク", "게임 안의 링크",
        "Enlaces en el juego", "Ссылки в игре", "Links no jogo", "Σύνδεσμοι στο παιχνίδι",
        "Verknüpfungen im Spiel", "Liens dans le jeu", "Liens dans le jeu", "Dowiązania w grze", "Посилання в грі";
    delete_data_row: "Mods, pilots, user files", "模组、驾驶员、用户文件", "模組、駕駛員、使用者檔案", "MOD、パイロット、ユーザーファイル", "모드, 파일럿, 사용자 파일",
        "Mods, pilotos, archivos de usuario", "Моды, пилоты, файлы пользователя", "Mods, pilotos, arquivos do usuário", "Mod, πιλότοι, αρχεία χρήστη",
        "Mods, Piloten, Benutzerdateien", "Mods, pilotes, fichiers utilisateur", "Mods, pilotes, fichiers utilisateur", "Mody, piloci, pliki użytkownika", "Моди, пілоти, файли користувача";
    delete_settings_row: "Profiles, settings, registry entry", "配置档、设置、注册表项", "設定檔、設定、登錄項目", "プロファイル、設定、レジストリ項目", "프로필, 설정, 레지스트리 항목",
        "Perfiles, ajustes, entrada del registro", "Профили, настройки, запись в реестре", "Perfis, configurações, entrada do registro", "Προφίλ, ρυθμίσεις, καταχώριση μητρώου",
        "Profile, Einstellungen, Registrierungseintrag", "Profils, paramètres, entrée du registre", "Profils, paramètres, entrée du registre", "Profile, ustawienia, wpis w rejestrze", "Профілі, налаштування, запис у реєстрі";
    delete_kept_chosen: "Kept, because you chose this folder:", "保留，因为这是你指定的文件夹：", "保留，因為這是你指定的資料夾：", "指定されたフォルダーのため残します：", "직접 지정한 폴더이므로 유지:",
        "Se conserva porque elegiste esta carpeta:", "Сохраняется, так как эту папку выбрали вы:", "Mantida, porque você escolheu esta pasta:", "Διατηρείται, επειδή επιλέξατε αυτόν τον φάκελο:",
        "Bleibt, weil du diesen Ordner gewählt hast:", "Conservé, car vous avez choisi ce dossier :", "Conservé, car vous avez choisi ce dossier :", "Zostaje, bo to wybrany przez ciebie folder:", "Залишається, бо цю теку обрали ви:";
    delete_kept_game: "Kept, because it is a folder of the game:", "保留，因为这是游戏的文件夹：", "保留，因為這是遊戲的資料夾：", "ゲームのフォルダーのため残します：", "게임의 폴더이므로 유지:",
        "Se conserva porque es una carpeta del juego:", "Сохраняется, так как это папка игры:", "Mantida, porque é uma pasta do jogo:", "Διατηρείται, επειδή είναι φάκελος του παιχνιδιού:",
        "Bleibt, weil es ein Ordner des Spiels ist:", "Conservé, car c'est un dossier du jeu :", "Conservé, car c'est un dossier du jeu :", "Zostaje, bo to folder gry:", "Залишається, бо це тека гри:";
    delete_kept_unproven: "Kept, because the manager cannot tell whether it made this folder:", "保留，因为管理器无法确定这个文件夹是否由它创建：", "保留，因為管理器無法確定這個資料夾是否由它建立：", "マネージャーが作成したフォルダーか確認できないため残します：", "매니저가 만든 폴더인지 확인할 수 없으므로 유지:",
        "Se conserva porque el gestor no puede saber si creó esta carpeta:", "Сохраняется, так как менеджер не может определить, создал ли он эту папку:", "Mantida, porque o gerenciador não sabe se criou esta pasta:", "Διατηρείται, επειδή ο διαχειριστής δεν μπορεί να ξέρει αν δημιούργησε αυτόν τον φάκελο:",
        "Bleibt, weil der Manager nicht erkennen kann, ob er diesen Ordner angelegt hat:", "Conservé, car le gestionnaire ne peut pas savoir s'il a créé ce dossier :", "Conservé, car le gestionnaire ne peut pas savoir s'il a créé ce dossier :", "Zostaje, bo menedżer nie wie, czy sam utworzył ten folder:", "Залишається, бо менеджер не може визначити, чи сам створив цю теку:";
    delete_export_first: "Export first…", "先导出…", "先匯出…", "先に書き出す…", "먼저 내보내기…",
        "Exportar antes…", "Сначала экспортировать…", "Exportar antes…", "Πρώτα εξαγωγή…",
        "Zuerst exportieren…", "Exporter d'abord…", "Exporter d'abord…", "Najpierw eksportuj…", "Спочатку експортувати…";
    delete_type_confirm: "Type DELETE to confirm", "输入 DELETE 以确认", "輸入 DELETE 以確認", "確認のため DELETE と入力してください", "확인하려면 DELETE를 입력하세요",
        "Escribe DELETE para confirmar", "Введите DELETE для подтверждения", "Digite DELETE para confirmar", "Πληκτρολογήστε DELETE για επιβεβαίωση",
        "Zum Bestätigen DELETE eingeben", "Tapez DELETE pour confirmer", "Tapez DELETE pour confirmer", "Wpisz DELETE, aby potwierdzić", "Введіть DELETE для підтвердження";
    delete_everything: "Delete everything", "全部删除", "全部刪除", "すべて削除", "모두 삭제",
        "Eliminar todo", "Удалить всё", "Excluir tudo", "Διαγραφή όλων",
        "Alles löschen", "Tout supprimer", "Tout supprimer", "Usuń wszystko", "Видалити все";
    delete_left_title: "Not everything was removed", "未能全部移除", "未能全部移除", "一部を削除できませんでした", "일부를 제거하지 못했습니다",
        "No se quitó todo", "Удалено не всё", "Nem tudo foi removido", "Δεν αφαιρέθηκαν όλα",
        "Nicht alles wurde entfernt", "Tout n'a pas été supprimé", "Tout n'a pas été supprimé", "Nie wszystko usunięto", "Видалено не все";
    delete_left_note: "Close whatever is using these, then try again. It picks up where it stopped.", "请关闭正在使用这些内容的程序，然后重试。会从中断处继续。", "請關閉正在使用這些項目的程式，然後重試。會從中斷處繼續。", "使用中のプログラムを閉じてから、もう一度お試しください。中断したところから再開します。", "사용 중인 프로그램을 닫고 다시 시도하세요. 중단된 지점부터 이어집니다.",
        "Cierra lo que los esté usando y vuelve a intentarlo. Continúa donde se quedó.", "Закройте то, что их использует, и повторите. Работа продолжится с места остановки.", "Feche o que estiver usando estes itens e tente de novo. Continua de onde parou.", "Κλείστε ό,τι τα χρησιμοποιεί και δοκιμάστε ξανά. Συνεχίζει από εκεί που σταμάτησε.",
        "Schließe, was diese verwendet, und versuche es erneut. Es geht dort weiter, wo es aufgehört hat.", "Fermez ce qui les utilise, puis réessayez. La suppression reprend où elle s'est arrêtée.", "Fermez ce qui les utilise, puis réessayez. La suppression reprend où elle s'est arrêtée.", "Zamknij to, co ich używa, i spróbuj ponownie. Usuwanie ruszy od miejsca przerwania.", "Закрийте те, що їх використовує, і спробуйте ще раз. Роботу буде продовжено з місця зупинки.";
    try_again: "Try again", "重试", "重試", "もう一度試す", "다시 시도",
        "Reintentar", "Повторить", "Tentar de novo", "Δοκιμή ξανά",
        "Erneut versuchen", "Réessayer", "Réessayer", "Spróbuj ponownie", "Спробувати ще раз";
    delete_done_game: "Removed from the game", "已从游戏中移除", "已從遊戲中移除", "ゲームから取り除きました", "게임에서 제거했습니다",
        "Quitado del juego", "Убрано из игры", "Removido do jogo", "Αφαιρέθηκαν από το παιχνίδι",
        "Aus dem Spiel entfernt", "Retiré du jeu", "Retiré du jeu", "Usunięto z gry", "Прибрано з гри";
    delete_done_all: "Everything was deleted", "已全部删除", "已全部刪除", "すべて削除しました", "모두 삭제했습니다",
        "Se eliminó todo", "Всё удалено", "Tudo foi excluído", "Όλα διαγράφηκαν",
        "Alles wurde gelöscht", "Tout a été supprimé", "Tout a été supprimé", "Wszystko usunięto", "Усе видалено";
    delete_not_ours: "Left alone, because the manager did not put it there:", "未改动，因为这不是管理器放置的：", "未變更，因為這不是管理器放置的：", "マネージャーが置いたものではないため残しました：", "매니저가 넣은 것이 아니므로 그대로 둠:",
        "No se tocó, porque el gestor no lo puso ahí:", "Не тронуто, так как это поместил не менеджер:", "Não alterado, porque não foi o gerenciador que colocou:", "Δεν πειράχτηκαν, επειδή δεν τα έβαλε εκεί ο διαχειριστής:",
        "Unverändert, weil der Manager es nicht dort abgelegt hat:", "Laissé en place, car le gestionnaire ne l'a pas mis là :", "Laissé en place, car le gestionnaire ne l'a pas mis là :", "Pozostawiono, bo nie umieścił tego menedżer:", "Залишено, бо це поклав туди не менеджер:";
    delete_close_game: "Close the game to delete data.", "关闭游戏后才能删除数据。", "關閉遊戲後才能刪除資料。", "データを削除するにはゲームを閉じてください。", "데이터를 삭제하려면 게임을 닫으세요.",
        "Cierra el juego para eliminar datos.", "Закройте игру, чтобы удалить данные.", "Feche o jogo para excluir dados.", "Κλείστε το παιχνίδι για να διαγράψετε δεδομένα.",
        "Schließe das Spiel, um Daten zu löschen.", "Fermez le jeu pour supprimer des données.", "Fermez le jeu pour supprimer des données.", "Zamknij grę, aby usunąć dane.", "Закрийте гру, щоб видалити дані.";
    delete_no_game_folder: "The game folder is not known.", "游戏文件夹未知。", "遊戲資料夾不明。", "ゲームフォルダーが不明です。", "게임 폴더를 알 수 없습니다.",
        "No se conoce la carpeta del juego.", "Папка игры неизвестна.", "A pasta do jogo não é conhecida.", "Ο φάκελος του παιχνιδιού δεν είναι γνωστός.",
        "Der Spielordner ist nicht bekannt.", "Le dossier du jeu est inconnu.", "Le dossier du jeu est inconnu.", "Folder gry jest nieznany.", "Тека гри невідома.";
    delete_drive_away: "The drive is not connected.", "该驱动器未连接。", "該磁碟機未連接。", "ドライブが接続されていません。", "드라이브가 연결되어 있지 않습니다.",
        "La unidad no está conectada.", "Диск не подключён.", "A unidade não está conectada.", "Η μονάδα δίσκου δεν είναι συνδεδεμένη.",
        "Das Laufwerk ist nicht angeschlossen.", "Le lecteur n'est pas connecté.", "Le lecteur n'est pas connecté.", "Dysk nie jest podłączony.", "Диск не під'єднано.";
    // Import.
    import_data: "Import data…", "导入数据…", "匯入資料…", "データを読み込む…", "데이터 가져오기…", "Importar datos…", "Импортировать данные…", "Importar dados…", "Εισαγωγή δεδομένων…", "Daten importieren…", "Importer des données…", "Importer des données…", "Importuj dane…", "Імпортувати дані…";
    your_data_note: "Back up your library, or move it to another PC.", "备份你的库，或将其转移到另一台电脑。", "備份你的收藏庫，或將其移到另一台電腦。", "ライブラリをバックアップしたり、別のPCへ移したりできます。", "라이브러리를 백업하거나 다른 PC로 옮깁니다.", "Haz una copia de tu biblioteca o llévala a otro PC.", "Сделайте копию библиотеки или перенесите её на другой ПК.", "Faça backup da sua biblioteca ou leve-a para outro PC.", "Κρατήστε αντίγραφο της βιβλιοθήκης σας ή μεταφέρετέ τη σε άλλο PC.", "Sichere deine Bibliothek oder übertrage sie auf einen anderen PC.", "Sauvegardez votre bibliothèque ou transférez-la sur un autre PC.", "Sauvegardez votre bibliothèque ou transférez-la sur un autre PC.", "Zrób kopię biblioteki lub przenieś ją na inny komputer.", "Зробіть копію бібліотеки або перенесіть її на інший ПК.";
    import_title: "Import data", "导入数据", "匯入資料", "データの読み込み", "데이터 가져오기", "Importar datos", "Импорт данных", "Importar dados", "Εισαγωγή δεδομένων", "Daten importieren", "Importer des données", "Importer des données", "Import danych", "Імпорт даних";
    import_adds: "Importing adds to what is here. Nothing is deleted or replaced.", "导入只会在现有内容上添加，不会删除或替换任何内容。", "匯入只會在現有內容上新增，不會刪除或取代任何內容。", "読み込みは今ある内容に追加するだけです。削除や置き換えはしません。", "가져오기는 지금 있는 것에 추가만 합니다. 아무것도 삭제하거나 바꾸지 않습니다.", "Importar solo añade a lo que hay. No se borra ni se reemplaza nada.", "Импорт только добавляет к имеющемуся. Ничего не удаляется и не заменяется.", "Importar apenas acrescenta ao que já existe. Nada é apagado ou substituído.", "Η εισαγωγή προσθέτει σε όσα υπάρχουν. Τίποτα δεν διαγράφεται ούτε αντικαθίσταται.", "Der Import fügt nur hinzu. Nichts wird gelöscht oder ersetzt.", "L'importation ajoute à ce qui est déjà là. Rien n'est supprimé ni remplacé.", "L'importation ajoute à ce qui est déjà là. Rien n'est supprimé ni remplacé.", "Import tylko dodaje do tego, co już jest. Nic nie jest usuwane ani zastępowane.", "Імпорт лише додає до наявного. Нічого не видаляється й не замінюється.";
    import_merge: "Add to my library", "添加到我的库", "新增至我的收藏庫", "ライブラリに追加", "내 라이브러리에 추가", "Añadir a mi biblioteca", "Добавить в мою библиотеку", "Adicionar à minha biblioteca", "Προσθήκη στη βιβλιοθήκη μου", "Zu meiner Bibliothek hinzufügen", "Ajouter à ma bibliothèque", "Ajouter à ma bibliothèque", "Dodaj do mojej biblioteki", "Додати до моєї бібліотеки";
    import_into_profile: "Into a new profile", "导入到新配置档", "匯入至新設定檔", "新しいプロファイルに読み込む", "새 프로필로 가져오기", "En un perfil nuevo", "В новый профиль", "Em um novo perfil", "Σε νέο προφίλ", "In ein neues Profil", "Dans un nouveau profil", "Dans un nouveau profil", "Do nowego profilu", "У новий профіль";
    import_profile_default: "Imported", "已导入", "已匯入", "読み込み", "가져옴", "Importado", "Импортированный", "Importado", "Εισαγμένο", "Importiert", "Importé", "Importé", "Zaimportowany", "Імпортований";
    import_button: "Import", "导入", "匯入", "読み込む", "가져오기", "Importar", "Импортировать", "Importar", "Εισαγωγή", "Importieren", "Importer", "Importer", "Importuj", "Імпортувати";
    importing: "Importing", "正在导入", "正在匯入", "読み込み中", "가져오는 중", "Importando", "Импорт", "Importando", "Γίνεται εισαγωγή", "Wird importiert", "Importation en cours", "Importation en cours", "Importowanie", "Імпорт";
    import_finished: "Import finished", "导入完成", "匯入完成", "読み込みが完了しました", "가져오기 완료", "Importación terminada", "Импорт завершён", "Importação concluída", "Η εισαγωγή ολοκληρώθηκε", "Import abgeschlossen", "Importation terminée", "Importation terminée", "Import zakończony", "Імпорт завершено";
    import_added: "Added", "已添加", "已新增", "追加しました", "추가됨", "Añadido", "Добавлено", "Adicionado", "Προστέθηκαν", "Hinzugefügt", "Ajouté", "Ajouté", "Dodano", "Додано";
    import_profiles: "Profiles", "配置档", "設定檔", "プロファイル", "프로필", "Perfiles", "Профили", "Perfis", "Προφίλ", "Profile", "Profils", "Profils", "Profile", "Профілі";
    import_skipped: "Skipped, you already have these:", "已跳过，你已经有这些：", "已略過，你已經有這些：", "すでにあるためスキップしました：", "이미 있어서 건너뜀:", "Omitidos porque ya los tienes:", "Пропущено, это у вас уже есть:", "Ignorados, você já tem estes:", "Παραλείφθηκαν, τα έχετε ήδη:", "Übersprungen, schon vorhanden:", "Ignorés, vous les avez déjà :", "Ignorés, vous les avez déjà :", "Pominięte, już je masz:", "Пропущено, це у вас уже є:";
    import_kept: "Added, but you still use your version:", "已添加，但仍使用你原来的版本：", "已新增，但仍使用你原本的版本：", "追加しましたが、使うのは今のバージョンのままです：", "추가했지만 사용 중인 버전은 그대로입니다:", "Añadidos, pero sigues usando tu versión:", "Добавлено, но используется ваша версия:", "Adicionados, mas você continua usando sua versão:", "Προστέθηκαν, αλλά χρησιμοποιείτε ακόμη τη δική σας έκδοση:", "Hinzugefügt, aber du nutzt weiter deine Version:", "Ajoutés, mais vous utilisez toujours votre version :", "Ajoutés, mais vous utilisez toujours votre version :", "Dodane, ale nadal używasz swojej wersji:", "Додано, але використовується ваша версія:";
    import_not_on: "Could not be switched on:", "未能启用：", "無法啟用：", "有効にできませんでした：", "켤 수 없었음:", "No se pudieron activar:", "Не удалось включить:", "Não foi possível ativar:", "Δεν ήταν δυνατή η ενεργοποίηση:", "Konnte nicht aktiviert werden:", "Impossible à activer :", "Impossible à activer :", "Nie udało się włączyć:", "Не вдалося ввімкнути:";
    import_cancelled: "Import cancelled. Nothing was changed.", "已取消导入。未做任何更改。", "已取消匯入。未做任何變更。", "読み込みをキャンセルしました。何も変更していません。", "가져오기를 취소했습니다. 아무것도 바뀌지 않았습니다.", "Importación cancelada. No se cambió nada.", "Импорт отменён. Ничего не изменено.", "Importação cancelada. Nada foi alterado.", "Η εισαγωγή ακυρώθηκε. Δεν άλλαξε τίποτα.", "Import abgebrochen. Nichts wurde geändert.", "Importation annulée. Rien n'a été modifié.", "Importation annulée. Rien n'a été modifié.", "Import anulowany. Nic nie zmieniono.", "Імпорт скасовано. Нічого не змінено.";
    import_not_export: "This file is not an export from the manager.", "此文件不是管理器导出的文件。", "此檔案不是管理器匯出的檔案。", "このファイルはマネージャーが書き出したものではありません。", "이 파일은 매니저가 내보낸 파일이 아닙니다.", "Este archivo no es una exportación del gestor.", "Этот файл не является экспортом менеджера.", "Este arquivo não é uma exportação do gerenciador.", "Αυτό το αρχείο δεν είναι εξαγωγή του διαχειριστή.", "Diese Datei ist kein Export des Managers.", "Ce fichier n'est pas un export du gestionnaire.", "Ce fichier n'est pas un export du gestionnaire.", "Ten plik nie jest eksportem z menedżera.", "Цей файл не є експортом менеджера.";
    import_newer: "This export was made by a newer version of the manager.", "此导出文件由更新版本的管理器创建。", "此匯出檔由較新版本的管理器建立。", "このファイルは新しいバージョンのマネージャーで書き出されたものです。", "이 파일은 더 새로운 버전의 매니저에서 만들어졌습니다.", "Esta exportación es de una versión más reciente del gestor.", "Этот экспорт создан более новой версией менеджера.", "Esta exportação foi feita por uma versão mais nova do gerenciador.", "Αυτή η εξαγωγή έγινε από νεότερη έκδοση του διαχειριστή.", "Dieser Export stammt von einer neueren Version des Managers.", "Cet export vient d'une version plus récente du gestionnaire.", "Cet export vient d'une version plus récente du gestionnaire.", "Ten eksport pochodzi z nowszej wersji menedżera.", "Цей експорт створено новішою версією менеджера.";
    import_unread: "Your settings, profiles or dates added could not be read.", "无法读取设置、配置档或添加日期。", "無法讀取設定、設定檔或新增日期。", "設定、プロファイル、または追加日を読み込めませんでした。", "설정, 프로필 또는 추가 날짜를 읽지 못했습니다.", "No se pudieron leer los ajustes, los perfiles o las fechas de alta.", "Не прочитаны настройки, профили или даты добавления.", "Não foi possível ler as configurações, os perfis ou as datas de adição.", "Δεν διαβάστηκαν οι ρυθμίσεις, τα προφίλ ή οι ημερομηνίες προσθήκης.", "Einstellungen, Profile oder Hinzufügedaten konnten nicht gelesen werden.", "Les paramètres, les profils ou les dates d'ajout sont illisibles.", "Les paramètres, les profils ou les dates d'ajout sont illisibles.", "Nie udało się odczytać ustawień, profili lub dat dodania.", "Не прочитано налаштування, профілі або дати додавання.";
    import_running: "The game is running. Close it to import.", "游戏正在运行。请关闭游戏后再导入。", "遊戲執行中。請關閉遊戲後再匯入。", "ゲームが実行中です。読み込むにはゲームを閉じてください。", "게임이 실행 중입니다. 가져오려면 게임을 닫으세요.", "El juego está en marcha. Ciérralo para importar.", "Игра запущена. Закройте её, чтобы импортировать.", "O jogo está em execução. Feche-o para importar.", "Το παιχνίδι εκτελείται. Κλείστε το για εισαγωγή.", "Das Spiel läuft. Schließe es, um zu importieren.", "Le jeu est en cours d'exécution. Fermez-le pour importer.", "Le jeu est en cours d'exécution. Fermez-le pour importer.", "Gra jest uruchomiona. Zamknij ją, aby importować.", "Гра запущена. Закрийте її, щоб імпортувати.";
    import_folders_changed: "The library folders changed while importing. Try again.", "导入过程中库文件夹发生了变化。请重试。", "匯入期間收藏庫資料夾已變更。請再試一次。", "読み込み中にライブラリのフォルダーが変更されました。もう一度お試しください。", "가져오는 동안 라이브러리 폴더가 바뀌었습니다. 다시 시도하세요.", "Las carpetas de la biblioteca cambiaron durante la importación. Inténtalo de nuevo.", "Папки библиотеки изменились во время импорта. Повторите попытку.", "As pastas da biblioteca mudaram durante a importação. Tente novamente.", "Οι φάκελοι της βιβλιοθήκης άλλαξαν κατά την εισαγωγή. Δοκιμάστε ξανά.", "Die Bibliotheksordner haben sich während des Imports geändert. Versuche es erneut.", "Les dossiers de la bibliothèque ont changé pendant l'importation. Réessayez.", "Les dossiers de la bibliothèque ont changé pendant l'importation. Réessayez.", "Foldery biblioteki zmieniły się podczas importu. Spróbuj ponownie.", "Теки бібліотеки змінилися під час імпорту. Спробуйте ще раз.";
    // Adding and managing mods with code.
    code_mods_drop: "Drop the zip of a mod that runs code on the window to add it.", "将运行代码的模组 zip 拖到窗口中即可添加。", "將執行程式碼的模組 zip 拖到視窗中即可新增。", "コードを実行するMODの zip をウィンドウにドロップすると追加できます。", "코드를 실행하는 모드의 zip을 창에 놓으면 추가됩니다.", "Suelta en la ventana el zip de un mod que ejecute código para añadirlo.", "Чтобы добавить мод, выполняющий код, перетащите его zip в окно.", "Solte na janela o zip de um mod que executa código para adicioná-lo.", "Σύρετε στο παράθυρο το zip ενός mod που εκτελεί κώδικα για να το προσθέσετε.", "Ziehe das Zip eines Mods, der Code ausführt, auf das Fenster, um ihn hinzuzufügen.", "Déposez dans la fenêtre le zip d'un mod qui exécute du code pour l'ajouter.", "Déposez dans la fenêtre le zip d'un mod qui exécute du code pour l'ajouter.", "Upuść na okno plik zip moda, który uruchamia kod, aby go dodać.", "Перетягніть у вікно zip мода, що виконує код, щоб додати його.";
    code_mods_note: "Changes apply at Launch. These mods run with full access to your Windows account. The manager can't tell whether a mod is safe.", "更改在启动时生效。这些模组以你的 Windows 账户的完整权限运行。管理器无法判断模组是否安全。", "變更在啟動時生效。這些模組以你的 Windows 帳戶完整權限執行。管理員無法判斷模組是否安全。", "変更は起動時に反映されます。これらのMODは、あなたの Windows アカウントのすべての権限で実行されます。マネージャーはMODが安全かどうかを判断できません。", "변경 사항은 실행할 때 적용됩니다. 이 모드는 Windows 계정의 모든 권한으로 실행됩니다. 관리자는 모드가 안전한지 판단할 수 없습니다.", "Los cambios se aplican al iniciar. Estos mods se ejecutan con acceso total a tu cuenta de Windows. El gestor no puede saber si un mod es seguro.", "Изменения применяются при запуске. Эти моды выполняются с полным доступом к вашей учётной записи Windows. Менеджер не может определить, безопасен ли мод.", "As mudanças valem ao iniciar. Esses mods são executados com acesso total à sua conta do Windows. O gerenciador não tem como saber se um mod é seguro.", "Οι αλλαγές εφαρμόζονται στην εκκίνηση. Αυτά τα mod εκτελούνται με πλήρη πρόσβαση στον λογαριασμό σας στα Windows. Ο διαχειριστής δεν μπορεί να ξέρει αν ένα mod είναι ασφαλές.", "Änderungen gelten beim Starten. Diese Mods laufen mit vollem Zugriff auf dein Windows-Konto. Der Manager kann nicht erkennen, ob ein Mod sicher ist.", "Les changements s'appliquent au lancement. Ces mods s'exécutent avec un accès complet à votre compte Windows. Le gestionnaire ne peut pas savoir si un mod est sûr.", "Les changements s'appliquent au lancement. Ces mods s'exécutent avec un accès complet à votre compte Windows. Le gestionnaire ne peut pas savoir si un mod est sûr.", "Zmiany działają po uruchomieniu gry. Te mody działają z pełnym dostępem do Twojego konta Windows. Menedżer nie potrafi ocenić, czy mod jest bezpieczny.", "Зміни застосовуються під час запуску. Ці моди виконуються з повним доступом до вашого облікового запису Windows. Менеджер не може визначити, чи безпечний мод.";
    code_mods_running: "The game is running. Changes to these mods apply the next time you launch.", "游戏正在运行。对这些模组的更改将在下次启动时生效。", "遊戲執行中。對這些模組的變更會在下次啟動時生效。", "ゲームが実行中です。これらのMODの変更は次回の起動時に反映されます。", "게임이 실행 중입니다. 이 모드의 변경 사항은 다음에 실행할 때 적용됩니다.", "El juego está en marcha. Los cambios en estos mods se aplicarán la próxima vez que lo inicies.", "Игра запущена. Изменения этих модов применятся при следующем запуске.", "O jogo está em execução. As mudanças nesses mods valem na próxima vez que você iniciar.", "Το παιχνίδι εκτελείται. Οι αλλαγές σε αυτά τα mod θα εφαρμοστούν στην επόμενη εκκίνηση.", "Das Spiel läuft. Änderungen an diesen Mods gelten beim nächsten Start.", "Le jeu est en cours d'exécution. Les changements de ces mods s'appliqueront au prochain lancement.", "Le jeu est en cours d'exécution. Les changements de ces mods s'appliqueront au prochain lancement.", "Gra jest uruchomiona. Zmiany w tych modach zadziałają przy następnym uruchomieniu.", "Гра запущена. Зміни цих модів застосуються під час наступного запуску.";
    installed_by_hand: "Installed by hand", "手动安装", "手動安裝", "手動で導入", "직접 설치함", "Instalados a mano", "Установлены вручную", "Instalados à mão", "Εγκατεστημένα με το χέρι", "Von Hand installiert", "Installés à la main", "Installés à la main", "Zainstalowane ręcznie", "Встановлені вручну";
    code_add_title: "Add this mod?", "添加此模组？", "要新增此模組嗎？", "このMODを追加しますか？", "이 모드를 추가할까요?", "¿Añadir este mod?", "Добавить этот мод?", "Adicionar este mod?", "Να προστεθεί αυτό το mod;", "Diesen Mod hinzufügen?", "Ajouter ce mod ?", "Ajouter ce mod?", "Dodać ten mod?", "Додати цей мод?";
    disclaimer_risk: "These mods run code on your PC and can access your files and the internet.", "这些模组会在你的电脑上运行代码，并可访问你的文件和网络。", "這些模組會在你的電腦上執行程式碼，並可存取你的檔案和網路。", "これらのMODはPC上でコードを実行し、ファイルやインターネットにアクセスできます。", "이 모드는 PC에서 코드를 실행하며 파일과 인터넷에 접근할 수 있습니다.", "Estos mods ejecutan código en tu PC y pueden acceder a tus archivos y a internet.", "Эти моды выполняют код на вашем ПК и имеют доступ к вашим файлам и интернету.", "Esses mods executam código no seu PC e podem acessar seus arquivos e a internet.", "Αυτά τα mod εκτελούν κώδικα στον υπολογιστή σας και έχουν πρόσβαση στα αρχεία σας και στο διαδίκτυο.", "Diese Mods führen Code auf deinem PC aus und können auf deine Dateien und das Internet zugreifen.", "Ces mods exécutent du code sur votre PC et peuvent accéder à vos fichiers et à Internet.", "Ces mods exécutent du code sur votre PC et peuvent accéder à vos fichiers et à Internet.", "Te mody uruchamiają kod na Twoim komputerze i mają dostęp do Twoich plików oraz internetu.", "Ці моди виконують код на вашому ПК і мають доступ до ваших файлів та інтернету.";
    disclaimer_trust: "The manager can't tell whether a mod is safe. Only add mods you trust, at your own risk.", "管理器无法判断模组是否安全。只添加你信任的模组，风险自负。", "管理員無法判斷模組是否安全。只新增你信任的模組，風險自負。", "マネージャーはMODが安全かどうかを判断できません。信頼できるMODだけを自己責任で追加してください。", "관리자는 모드가 안전한지 판단할 수 없습니다. 신뢰하는 모드만 본인 책임으로 추가하세요.", "El gestor no puede saber si un mod es seguro. Añade solo mods en los que confíes, bajo tu responsabilidad.", "Менеджер не может определить, безопасен ли мод. Добавляйте только моды, которым доверяете, на свой риск.", "O gerenciador não tem como saber se um mod é seguro. Adicione só mods em que você confia, por sua conta e risco.", "Ο διαχειριστής δεν μπορεί να ξέρει αν ένα mod είναι ασφαλές. Προσθέτετε μόνο mod που εμπιστεύεστε, με δική σας ευθύνη.", "Der Manager kann nicht erkennen, ob ein Mod sicher ist. Füge nur Mods hinzu, denen du vertraust, auf eigene Gefahr.", "Le gestionnaire ne peut pas savoir si un mod est sûr. N'ajoutez que des mods de confiance, à vos risques.", "Le gestionnaire ne peut pas savoir si un mod est sûr. N'ajoutez que des mods de confiance, à vos risques.", "Menedżer nie potrafi ocenić, czy mod jest bezpieczny. Dodawaj tylko mody, którym ufasz, na własne ryzyko.", "Менеджер не може визначити, чи безпечний мод. Додавайте лише моди, яким довіряєте, на власний ризик.";
    findings_intro: "Worth a look in its files:", "文件中值得留意的内容：", "檔案中值得留意的內容：", "ファイル内で確認しておきたい点：", "파일에서 살펴볼 만한 것:", "Conviene revisar en sus archivos:", "Стоит обратить внимание в файлах:", "Vale conferir nos arquivos:", "Αξίζει να δείτε στα αρχεία του:", "Einen Blick wert in seinen Dateien:", "À examiner dans ses fichiers :", "À examiner dans ses fichiers :", "Warto sprawdzić w jego plikach:", "Варто звернути увагу у файлах:";
    findings_none: "Nothing to report was found in its files. This does not mean the mod is safe.", "文件中未发现需要报告的内容。这并不表示该模组是安全的。", "檔案中未發現需要回報的內容。這並不表示該模組是安全的。", "ファイルに報告すべきものは見つかりませんでした。このMODが安全だという意味ではありません。", "파일에서 알릴 만한 것을 찾지 못했습니다. 그렇다고 이 모드가 안전하다는 뜻은 아닙니다.", "No se encontró nada que señalar en sus archivos. Esto no significa que el mod sea seguro.", "В файлах не найдено ничего, о чём стоило бы сообщить. Это не значит, что мод безопасен.", "Nada a relatar foi encontrado nos arquivos. Isso não significa que o mod seja seguro.", "Δεν βρέθηκε κάτι προς αναφορά στα αρχεία του. Αυτό δεν σημαίνει ότι το mod είναι ασφαλές.", "In seinen Dateien wurde nichts Meldenswertes gefunden. Das heißt nicht, dass der Mod sicher ist.", "Rien à signaler n'a été trouvé dans ses fichiers. Cela ne veut pas dire que le mod est sûr.", "Rien à signaler n'a été trouvé dans ses fichiers. Cela ne veut pas dire que le mod est sûr.", "W jego plikach nie znaleziono nic do zgłoszenia. To nie znaczy, że mod jest bezpieczny.", "У файлах не знайдено нічого, про що варто повідомити. Це не означає, що мод безпечний.";
    findings_programs: "Runs other programs", "运行其他程序", "執行其他程式", "他のプログラムを実行", "다른 프로그램 실행", "Ejecuta otros programas", "Запускает другие программы", "Executa outros programas", "Εκτελεί άλλα προγράμματα", "Startet andere Programme", "Lance d'autres programmes", "Lance d'autres programmes", "Uruchamia inne programy", "Запускає інші програми";
    findings_native: "Loads native code", "加载本机代码", "載入原生程式碼", "ネイティブコードを読み込む", "네이티브 코드 로드", "Carga código nativo", "Загружает машинный код", "Carrega código nativo", "Φορτώνει εγγενή κώδικα", "Lädt nativen Code", "Charge du code natif", "Charge du code natif", "Wczytuje kod natywny", "Завантажує машинний код";
    findings_network: "Uses the network", "使用网络", "使用網路", "ネットワークを使用", "네트워크 사용", "Usa la red", "Использует сеть", "Usa a rede", "Χρησιμοποιεί το δίκτυο", "Nutzt das Netzwerk", "Utilise le réseau", "Utilise le réseau", "Korzysta z sieci", "Використовує мережу";
    findings_dynamic: "Builds code or calls by name", "生成代码或按名称调用", "產生程式碼或依名稱呼叫", "コードを生成、または名前で呼び出す", "코드를 생성하거나 이름으로 호출", "Genera código o llama por nombre", "Создаёт код или вызывает по имени", "Gera código ou chama por nome", "Δημιουργεί κώδικα ή καλεί με όνομα", "Erzeugt Code oder ruft per Namen auf", "Génère du code ou appelle par nom", "Génère du code ou appelle par nom", "Tworzy kod lub wywołuje po nazwie", "Створює код або викликає за назвою";
    findings_packs: "Loads packed files", "加载打包文件", "載入封裝檔案", "パックされたファイルを読み込む", "패키지 파일 로드", "Carga archivos empaquetados", "Загружает упакованные файлы", "Carrega arquivos empacotados", "Φορτώνει συσκευασμένα αρχεία", "Lädt gepackte Dateien", "Charge des fichiers empaquetés", "Charge des fichiers empaquetés", "Wczytuje spakowane pliki", "Завантажує запаковані файли";
    findings_unchecked: "Can't be checked", "无法检查", "無法檢查", "確認できないもの", "확인할 수 없음", "No se puede revisar", "Нельзя проверить", "Não dá para verificar", "Δεν μπορεί να ελεγχθεί", "Nicht prüfbar", "Impossible à vérifier", "Impossible à vérifier", "Nie można sprawdzić", "Не можна перевірити";
    finding_new: "NEW", "新", "新", "新規", "신규", "NUEVO", "НОВОЕ", "NOVO", "ΝΕΟ", "NEU", "NOUVEAU", "NOUVEAU", "NOWE", "НОВЕ";
    i_understand: "I understand", "我明白", "我明白", "理解しました", "이해했습니다", "Lo entiendo", "Я понимаю", "Entendi", "Καταλαβαίνω", "Ich verstehe", "J'ai compris", "J'ai compris", "Rozumiem", "Я розумію";
    code_add: "Add", "添加", "新增", "追加", "추가", "Añadir", "Добавить", "Adicionar", "Προσθήκη", "Hinzufügen", "Ajouter", "Ajouter", "Dodaj", "Додати";
    code_update: "Update", "更新", "更新", "更新", "업데이트", "Actualizar", "Обновить", "Atualizar", "Ενημέρωση", "Aktualisieren", "Mettre à jour", "Mettre à jour", "Zaktualizuj", "Оновити";
    code_add_separate: "Add as a separate mod", "作为单独的模组添加", "新增為獨立模組", "別のMODとして追加", "별도의 모드로 추가", "Añadir como mod aparte", "Добавить как отдельный мод", "Adicionar como mod separado", "Προσθήκη ως ξεχωριστό mod", "Als eigenen Mod hinzufügen", "Ajouter comme mod séparé", "Ajouter comme mod séparé", "Dodaj jako osobny mod", "Додати як окремий мод";
    code_accept: "Accept", "接受", "接受", "同意する", "수락", "Aceptar", "Принять", "Aceitar", "Αποδοχή", "Akzeptieren", "Accepter", "Accepter", "Akceptuję", "Прийняти";
    fact_runs: "Runs", "运行", "執行", "実行", "실행", "Ejecuta", "Запускает", "Executa", "Εκτελεί", "Führt aus", "Exécute", "Exécute", "Uruchamia", "Запускає";
    fact_adds: "Adds to the game", "添加到游戏", "加入遊戲", "ゲームに追加", "게임에 추가", "Añade al juego", "Добавляет в игру", "Adiciona ao jogo", "Προσθέτει στο παιχνίδι", "Fügt dem Spiel hinzu", "Ajoute au jeu", "Ajoute au jeu", "Dodaje do gry", "Додає до гри";
    fact_also: "Also adds", "另外添加", "另外新增", "ほかに追加", "추가로 함께", "Además añade", "Также добавляет", "Também adiciona", "Προσθέτει επίσης", "Fügt außerdem hinzu", "Ajoute aussi", "Ajoute aussi", "Dodaje także", "Також додає";
    fact_clashes: "May clash with", "可能冲突", "可能衝突", "競合の可能性", "충돌 가능", "Puede chocar con", "Возможен конфликт с", "Pode conflitar com", "Πιθανή σύγκρουση με", "Mögliche Konflikte", "Conflit possible avec", "Conflit possible avec", "Możliwy konflikt z", "Можливий конфлікт з";
    fact_separate_clash: "If added separately, may clash with", "单独添加时可能冲突", "獨立新增時可能衝突", "別に追加した場合の競合の可能性", "따로 추가하면 충돌 가능", "Si se añade aparte, puede chocar con", "Если добавить отдельно, возможен конфликт с", "Se adicionado à parte, pode conflitar com", "Αν προστεθεί ξεχωριστά, πιθανή σύγκρουση με", "Konflikte bei getrenntem Hinzufügen", "En ajout séparé, conflit possible avec", "En ajout séparé, conflit possible avec", "Jako osobny może kolidować z", "Якщо додати окремо, можливий конфлікт з";
    fact_none: "None", "无", "無", "なし", "없음", "Ninguno", "Нет", "Nenhum", "Κανένα", "Keine", "Aucun", "Aucun", "Brak", "Немає";
    fact_multiplayer: "Multiplayer", "联机", "連線遊玩", "マルチプレイ", "멀티플레이", "Multijugador", "Мультиплеер", "Multijogador", "Πολλοί παίκτες", "Mehrspieler", "Multijoueur", "Multijoueur", "Gra wieloosobowa", "Мережева гра";
    fact_code_mod: "Other players see CODE MOD", "其他玩家会看到 CODE MOD", "其他玩家會看到 CODE MOD", "ほかのプレイヤーに CODE MOD と表示されます", "다른 플레이어에게 CODE MOD로 표시됩니다", "Los demás jugadores ven CODE MOD", "Другие игроки видят CODE MOD", "Os outros jogadores veem CODE MOD", "Οι άλλοι παίκτες βλέπουν CODE MOD", "Andere Spieler sehen CODE MOD", "Les autres joueurs voient CODE MOD", "Les autres joueurs voient CODE MOD", "Inni gracze widzą CODE MOD", "Інші гравці бачать CODE MOD";
    code_replaces_loader: "This mod replaces the game's mod loader. Other mods may stop working.", "此模组会替换游戏的模组加载器。其他模组可能会停止工作。", "此模組會取代遊戲的模組載入器。其他模組可能會停止運作。", "このMODはゲームのMODローダーを置き換えます。ほかのMODが動かなくなることがあります。", "이 모드는 게임의 모드 로더를 대체합니다. 다른 모드가 작동하지 않을 수 있습니다.", "Este mod reemplaza el cargador de mods del juego. Otros mods pueden dejar de funcionar.", "Этот мод заменяет загрузчик модов игры. Другие моды могут перестать работать.", "Este mod substitui o carregador de mods do jogo. Outros mods podem parar de funcionar.", "Αυτό το mod αντικαθιστά τον φορτωτή mod του παιχνιδιού. Άλλα mod μπορεί να σταματήσουν να λειτουργούν.", "Dieser Mod ersetzt den Mod-Loader des Spiels. Andere Mods funktionieren dann möglicherweise nicht mehr.", "Ce mod remplace le chargeur de mods du jeu. D'autres mods peuvent cesser de fonctionner.", "Ce mod remplace le chargeur de mods du jeu. D'autres mods peuvent cesser de fonctionner.", "Ten mod zastępuje program ładujący mody w grze. Inne mody mogą przestać działać.", "Цей мод замінює завантажувач модів гри. Інші моди можуть перестати працювати.";
    fact_left_out: "Left out", "未安装", "未安裝", "除外", "제외됨", "Se omite", "Не устанавливается", "Fica de fora", "Παραλείπονται", "Ausgelassen", "Laissé de côté", "Laissé de côté", "Pominięte", "Не встановлюється";
    fact_settings_left_out: "Settings not used", "未使用的设置", "未使用的設定", "使わない設定", "사용하지 않는 설정", "Ajustes no usados", "Настройки не используются", "Configurações não usadas", "Ρυθμίσεις που δεν χρησιμοποιούνται", "Nicht verwendete Einstellungen", "Réglages non utilisés", "Réglages non utilisés", "Nieużywane ustawienia", "Невикористані налаштування";
    fact_moved: "Moved over", "迁移过来", "移轉過來", "引き継ぎ", "옮겨짐", "Se traslada", "Переносится", "É transferido", "Μεταφέρονται", "Wird übernommen", "Transféré", "Transféré", "Przenoszone", "Переноситься";
    fact_missing: "Not found", "未找到", "找不到", "見つかりません", "찾을 수 없음", "No encontrado", "Не найдено", "Não encontrado", "Δεν βρέθηκαν", "Nicht gefunden", "Introuvable", "Introuvable", "Nie znaleziono", "Не знайдено";
    version_in_use_now: "IN USE NOW", "当前使用", "目前使用", "使用中", "현재 사용 중", "EN USO", "СЕЙЧАС", "EM USO", "ΣΕ ΧΡΗΣΗ", "AKTUELL", "ACTUELLE", "ACTUELLE", "OBECNA", "ЗАРАЗ";
    version_new: "NEW", "新版本", "新版本", "新規", "새 버전", "NUEVA", "НОВАЯ", "NOVA", "ΝΕΑ", "NEU", "NOUVELLE", "NOUVELLE", "NOWA", "НОВА";
    badge_clash: "CLASH", "冲突", "衝突", "競合", "충돌", "CHOQUE", "КОНФЛИКТ", "CONFLITO", "ΣΥΓΚΡΟΥΣΗ", "KONFLIKT", "CONFLIT", "CONFLIT", "KONFLIKT", "КОНФЛІКТ";
    badge_overridden: "OVERRIDDEN", "已被覆盖", "已被覆寫", "上書きあり", "덮어씀", "ANULADO", "ПЕРЕОПРЕДЕЛЁН", "SUBSTITUÍDO", "ΠΑΡΑΚΑΜΦΘΗΚΕ", "ÜBERSCHRIEBEN", "REMPLACÉ", "REMPLACÉ", "NADPISANY", "ПЕРЕВИЗНАЧЕНО";
    overridden_hover: "Your own settings win over this mod's:", "你自己的设置优先于此模组的设置：", "你自己的設定優先於此模組的設定：", "自分の設定がこのMODの設定より優先されています：", "직접 정한 설정이 이 모드의 설정보다 우선합니다:", "Tus propios ajustes tienen prioridad sobre los de este mod:", "Ваши настройки важнее настроек этого мода:", "Suas configurações valem mais que as deste mod:", "Οι δικές σου ρυθμίσεις υπερισχύουν αυτού του mod:", "Deine eigenen Einstellungen haben Vorrang vor denen dieses Mods:", "Vos propres réglages l'emportent sur ceux de ce mod :", "Vos propres réglages l'emportent sur ceux de ce mod :", "Twoje ustawienia mają pierwszeństwo przed ustawieniami tego moda:", "Ваші налаштування мають перевагу над налаштуваннями цього мода:";
    overridden_by_hand: "your line in override.cfg", "你在 override.cfg 中写的行", "你在 override.cfg 中寫的行", "override.cfg に自分で書いた行", "override.cfg에 직접 쓴 줄", "tu línea en override.cfg", "ваша строка в override.cfg", "sua linha no override.cfg", "η γραμμή σου στο override.cfg", "deine Zeile in override.cfg", "votre ligne dans override.cfg", "votre ligne dans override.cfg", "twój wiersz w override.cfg", "ваш рядок в override.cfg";
    overridden_by_manual: "your overrides file", "你的覆盖设置文件", "你的覆寫設定檔", "自分の上書き設定ファイル", "내 덮어쓰기 파일", "tu archivo de ajustes propios", "ваш файл переопределений", "seu arquivo de substituições", "το αρχείο παρακάμψεών σου", "deine Datei mit Überschreibungen", "votre fichier de remplacements", "votre fichier de remplacements", "twój plik nadpisań", "ваш файл перевизначень";
    edit_overrides: "Edit my overrides", "编辑我的覆盖设置", "編輯我的覆寫設定", "自分の上書き設定を編集", "내 덮어쓰기 편집", "Editar mis ajustes propios", "Изменить мои переопределения", "Editar minhas substituições", "Επεξεργασία των παρακάμψεών μου", "Meine Überschreibungen bearbeiten", "Modifier mes remplacements", "Modifier mes remplacements", "Edytuj moje nadpisania", "Редагувати мої перевизначення";
    edit_overrides_hover: "Opens a file for settings that win over your mods and over override.cfg. Changes apply at Launch.", "打开一个文件，其中的设置优先于模组和 override.cfg。更改在启动游戏时生效。", "開啟一個檔案，其中的設定優先於模組和 override.cfg。變更在啟動遊戲時生效。", "MODや override.cfg より優先される設定のファイルを開きます。変更は起動時に反映されます。", "모드와 override.cfg보다 우선하는 설정 파일을 엽니다. 변경 사항은 실행할 때 적용됩니다.", "Abre un archivo con ajustes que tienen prioridad sobre tus mods y override.cfg. Los cambios se aplican al iniciar el juego.", "Открывает файл настроек, которые важнее модов и override.cfg. Изменения применяются при запуске игры.", "Abre um arquivo com configurações que valem mais que seus mods e o override.cfg. As mudanças são aplicadas ao iniciar o jogo.", "Ανοίγει ένα αρχείο με ρυθμίσεις που υπερισχύουν των mod και του override.cfg. Οι αλλαγές εφαρμόζονται στην εκκίνηση του παιχνιδιού.", "Öffnet eine Datei mit Einstellungen, die Vorrang vor deinen Mods und override.cfg haben. Änderungen gelten ab dem Spielstart.", "Ouvre un fichier de réglages qui l'emportent sur vos mods et sur override.cfg. Les changements s'appliquent au lancement du jeu.", "Ouvre un fichier de réglages qui l'emportent sur vos mods et sur override.cfg. Les changements s'appliquent au lancement du jeu.", "Otwiera plik z ustawieniami, które mają pierwszeństwo przed modami i override.cfg. Zmiany działają od uruchomienia gry.", "Відкриває файл налаштувань, які мають перевагу над модами та override.cfg. Зміни застосовуються під час запуску гри.";
    overrides_kept_out: "Your overrides are not in the game either, because the manager can't add them to your override.cfg.", "你的覆盖设置也未放入游戏，因为管理器无法将其添加到 override.cfg。", "你的覆寫設定也未放入遊戲，因為管理器無法將其加入 override.cfg。", "override.cfg に追加できないため、自分の上書き設定もゲームに入っていません。", "override.cfg에 추가할 수 없어 내 덮어쓰기도 게임에 넣지 않았습니다.", "Tus ajustes propios tampoco están en el juego, porque el gestor no puede añadirlos a tu override.cfg.", "Ваши переопределения тоже не добавлены в игру: менеджер не может дописать их в ваш override.cfg.", "Suas substituições também não estão no jogo, porque o gerenciador não consegue adicioná-las ao seu override.cfg.", "Ούτε οι παρακάμψεις σου είναι στο παιχνίδι, γιατί ο διαχειριστής δεν μπορεί να τις προσθέσει στο override.cfg σου.", "Auch deine Überschreibungen sind nicht im Spiel, weil der Manager sie nicht in deine override.cfg eintragen kann.", "Vos remplacements ne sont pas non plus dans le jeu, car le gestionnaire ne peut pas les ajouter à votre override.cfg.", "Vos remplacements ne sont pas non plus dans le jeu, car le gestionnaire ne peut pas les ajouter à votre override.cfg.", "Twoich nadpisań też nie ma w grze, bo menedżer nie może dodać ich do pliku override.cfg.", "Ваші перевизначення теж не додано до гри: менеджер не може дописати їх до вашого override.cfg.";
    overrides_second_file: "None of your overrides is in the game, because your overrides file loads a second settings file.", "你的覆盖设置均未放入游戏，因为覆盖设置文件会加载第二个设置文件。", "你的覆寫設定均未放入遊戲，因為覆寫設定檔會載入第二個設定檔。", "上書き設定ファイルが別の設定ファイルを読み込むため、自分の上書き設定はゲームに入っていません。", "내 덮어쓰기 파일이 다른 설정 파일을 불러오므로 덮어쓰기를 게임에 넣지 않았습니다.", "Ninguno de tus ajustes propios está en el juego, porque su archivo carga un segundo archivo de ajustes.", "Ваши переопределения не добавлены в игру: их файл загружает второй файл настроек.", "Nenhuma das suas substituições está no jogo, porque o arquivo delas carrega um segundo arquivo de configurações.", "Καμία παράκαμψή σου δεν είναι στο παιχνίδι, γιατί το αρχείο τους φορτώνει δεύτερο αρχείο ρυθμίσεων.", "Keine deiner Überschreibungen ist im Spiel, weil ihre Datei eine zweite Einstellungsdatei lädt.", "Aucun de vos remplacements n'est dans le jeu, car leur fichier charge un second fichier de paramètres.", "Aucun de vos remplacements n'est dans le jeu, car leur fichier charge un second fichier de paramètres.", "Żadnego z twoich nadpisań nie ma w grze, bo ich plik wczytuje drugi plik ustawień.", "Ваші перевизначення не додано до гри: їхній файл завантажує другий файл налаштувань.";
    delete_override_settings: "Settings in override.cfg", "override.cfg 中的设置", "override.cfg 中的設定", "override.cfg 内の設定", "override.cfg의 설정", "Ajustes en override.cfg", "Настройки в override.cfg", "Configurações no override.cfg", "Ρυθμίσεις στο override.cfg", "Einstellungen in override.cfg", "Réglages dans override.cfg", "Réglages dans override.cfg", "Ustawienia w override.cfg", "Налаштування в override.cfg";
    badge_replaces: "REPLACES GAME", "替换游戏", "取代遊戲", "ゲームを置換", "게임 대체", "REEMPLAZA EL JUEGO", "ЗАМЕНЯЕТ ИГРУ", "SUBSTITUI O JOGO", "ΑΝΤΙΚΑΘΙΣΤΑ", "ERSETZT SPIEL", "REMPLACE LE JEU", "REMPLACE LE JEU", "ZASTĘPUJE GRĘ", "ЗАМІНЮЄ ГРУ";
    replaces_game_hover: "This replaces part of the game itself.", "它替换了游戏本身的一部分。", "它取代了遊戲本身的一部分。", "ゲーム本体の一部を置き換えます。", "게임 자체의 일부를 대체합니다.", "Reemplaza una parte del propio juego.", "Это заменяет часть самой игры.", "Isso substitui parte do próprio jogo.", "Αντικαθιστά μέρος του ίδιου του παιχνιδιού.", "Das ersetzt einen Teil des Spiels selbst.", "Cela remplace une partie du jeu lui-même.", "Cela remplace une partie du jeu lui-même.", "To zastępuje część samej gry.", "Це замінює частину самої гри.";
    code_priority_hover: "Where two mods bring the same file or setting, the higher number wins. Ordinary mods are ordered in the game's MODS menu.", "两个模组带来相同的文件或设置时，数字较大的优先。普通模组的顺序在游戏的 MODS 菜单中设置。", "兩個模組帶來相同的檔案或設定時，數字較大的優先。一般模組的順序在遊戲的 MODS 選單中設定。", "2つのMODに同じファイルや設定がある場合、数字の大きい方が優先されます。通常のMODの順序はゲームの MODS メニューで設定します。", "두 모드에 같은 파일이나 설정이 있으면 숫자가 큰 쪽이 우선합니다. 일반 모드의 순서는 게임의 MODS 메뉴에서 설정합니다.", "Si dos mods traen el mismo archivo o ajuste, gana el número más alto. Los mods normales se ordenan en el menú MODS del juego.", "Если два мода содержат один и тот же файл или настройку, побеждает больший номер. Порядок обычных модов задаётся в меню MODS игры.", "Se dois mods trazem o mesmo arquivo ou configuração, vale o número maior. A ordem dos mods comuns é definida no menu MODS do jogo.", "Όταν δύο mod φέρνουν το ίδιο αρχείο ή ρύθμιση, υπερισχύει ο μεγαλύτερος αριθμός. Η σειρά των κανονικών mod ορίζεται στο μενού MODS του παιχνιδιού.", "Bringen zwei Mods dieselbe Datei oder Einstellung mit, gewinnt die höhere Nummer. Gewöhnliche Mods werden im MODS-Menü des Spiels geordnet.", "Si deux mods apportent le même fichier ou réglage, le numéro le plus élevé l'emporte. L'ordre des mods ordinaires se règle dans le menu MODS du jeu.", "Si deux mods apportent le même fichier ou réglage, le numéro le plus élevé l'emporte. L'ordre des mods ordinaires se règle dans le menu MODS du jeu.", "Gdy dwa mody mają ten sam plik lub ustawienie, wygrywa wyższy numer. Kolejność zwykłych modów ustawia się w menu MODS gry.", "Якщо два моди містять той самий файл або налаштування, перемагає більший номер. Порядок звичайних модів задається в меню MODS гри.";
    clash_intro: "The mod with the higher number wins. To change that, right-click a mod and choose Move up or Move down.", "数字较大的模组优先。要改变顺序，请右键单击模组，然后选择“上移”或“下移”。", "數字較大的模組優先。要改變順序，請以右鍵按一下模組，然後選擇「上移」或「下移」。", "数字の大きいMODが優先されます。変えるには、MODを右クリックして「上へ移動」または「下へ移動」を選びます。", "숫자가 큰 모드가 우선합니다. 바꾸려면 모드를 마우스 오른쪽 버튼으로 클릭하고 '위로 이동' 또는 '아래로 이동'을 선택하세요.", "Gana el mod con el número más alto. Para cambiarlo, haz clic derecho en un mod y elige Subir o Bajar.", "Побеждает мод с большим номером. Чтобы изменить это, щёлкните мод правой кнопкой и выберите «Выше» или «Ниже».", "Vale o mod com o número maior. Para mudar, clique com o botão direito em um mod e escolha Mover para cima ou Mover para baixo.", "Υπερισχύει το mod με τον μεγαλύτερο αριθμό. Για αλλαγή, κάντε δεξί κλικ σε ένα mod και επιλέξτε Μετακίνηση πάνω ή Μετακίνηση κάτω.", "Der Mod mit der höheren Nummer gewinnt. Zum Ändern einen Mod rechtsklicken und „Nach oben“ oder „Nach unten“ wählen.", "Le mod au numéro le plus élevé l'emporte. Pour changer, faites un clic droit sur un mod, puis choisissez Monter ou Descendre.", "Le mod au numéro le plus élevé l'emporte. Pour changer, faites un clic droit sur un mod, puis choisissez Monter ou Descendre.", "Wygrywa mod z wyższym numerem. Aby to zmienić, kliknij mod prawym przyciskiem i wybierz „W górę” lub „W dół”.", "Перемагає мод із більшим номером. Щоб змінити це, клацніть мод правою кнопкою й виберіть «Вище» або «Нижче».";
    clash_used: "Used", "采用", "採用", "使用", "사용", "Se usa", "Используется", "Usado", "Χρησιμοποιείται", "Verwendet", "Utilisé", "Utilisé", "Używany", "Використовується";
    clash_over: "Overridden", "被覆盖", "被覆蓋", "上書き", "덮어씀", "Sustituido", "Перекрыто", "Substituído", "Αντικαθίσταται", "Überschrieben", "Remplacé", "Remplacé", "Nadpisany", "Перекрито";
    clash_warning: "Mixing files from two mods can break either of them. Mods can also clash inside the game in ways the manager can't see.", "混用两个模组的文件可能使任一模组出错。模组还可能在游戏内以管理器无法发现的方式冲突。", "混用兩個模組的檔案可能使任一模組出錯。模組還可能在遊戲內以管理員無法發現的方式衝突。", "2つのMODのファイルを混ぜると、どちらかが壊れることがあります。また、マネージャーには分からない形でゲーム内で競合することもあります。", "두 모드의 파일을 섞으면 어느 한쪽이 망가질 수 있습니다. 관리자가 알 수 없는 방식으로 게임 안에서 충돌할 수도 있습니다.", "Mezclar archivos de dos mods puede romper cualquiera de ellos. Los mods también pueden chocar dentro del juego sin que el gestor lo vea.", "Смешение файлов двух модов может сломать любой из них. Моды могут конфликтовать и внутри игры так, что менеджер этого не увидит.", "Misturar arquivos de dois mods pode quebrar qualquer um deles. Os mods também podem conflitar dentro do jogo de formas que o gerenciador não vê.", "Η ανάμειξη αρχείων δύο mod μπορεί να χαλάσει οποιοδήποτε από τα δύο. Τα mod μπορεί επίσης να συγκρούονται μέσα στο παιχνίδι χωρίς να το βλέπει ο διαχειριστής.", "Dateien zweier Mods zu mischen kann jeden der beiden kaputt machen. Mods können sich auch im Spiel in die Quere kommen, ohne dass der Manager es sieht.", "Mélanger les fichiers de deux mods peut casser l'un ou l'autre. Les mods peuvent aussi entrer en conflit dans le jeu sans que le gestionnaire le voie.", "Mélanger les fichiers de deux mods peut briser l'un ou l'autre. Les mods peuvent aussi entrer en conflit dans le jeu sans que le gestionnaire le voie.", "Mieszanie plików dwóch modów może zepsuć każdy z nich. Mody mogą też kolidować w grze w sposób, którego menedżer nie widzi.", "Змішування файлів двох модів може зламати будь-який із них. Моди також можуть конфліктувати в грі так, що менеджер цього не побачить.";
    code_delete_keeps: "Its mods, if any, stay in your list.", "它附带的模组（如有）会保留在列表中。", "它附帶的模組（如有）會保留在清單中。", "付属のMODがある場合は、リストに残ります。", "함께 온 모드가 있으면 목록에 남습니다.", "Sus mods, si los hay, se quedan en tu lista.", "Его моды, если они есть, останутся в списке.", "Os mods dele, se houver, continuam na sua lista.", "Τα mod του, αν υπάρχουν, μένουν στη λίστα σας.", "Seine Mods, falls vorhanden, bleiben in deiner Liste.", "Ses mods, s'il y en a, restent dans votre liste.", "Ses mods, s'il y en a, restent dans votre liste.", "Jego mody, jeśli są, zostają na liście.", "Його моди, якщо є, залишаться у списку.";
    code_unpacking: "Unpacking", "正在解压", "正在解壓縮", "展開中", "압축 푸는 중", "Descomprimiendo", "Распаковка", "Descompactando", "Αποσυμπίεση", "Entpacken", "Décompression", "Décompression", "Rozpakowywanie", "Розпакування";
    export_code_mods: "Mods with code", "含代码的模组", "含程式碼的模組", "コード入りMOD", "코드 포함 모드", "Mods con código", "Моды с кодом", "Mods com código", "Mod με κώδικα", "Mods mit Code", "Mods avec code", "Mods avec code", "Mody z kodem", "Моди з кодом";
    // A game on a drive without links.
    details: "Details", "详情", "詳情", "詳細", "자세히", "Detalles", "Подробнее", "Detalhes", "Λεπτομέρειες", "Details", "Détails", "Détails", "Szczegóły", "Докладніше";
    compat_mode: "Compatibility mode", "兼容模式", "相容模式", "互換モード", "호환 모드", "Modo de compatibilidad", "Режим совместимости", "Modo de compatibilidade", "Λειτουργία συμβατότητας", "Kompatibilitätsmodus", "Mode de compatibilité", "Mode de compatibilité", "Tryb zgodności", "Режим сумісності";
    compat_mode_note: "Your game is on a drive that isn't NTFS, such as exFAT or FAT32. Mods and custom pilots are copied into the game, so they take up extra space. The mod manager can't handle mods with code in compatibility mode. Install those by hand.", "游戏所在的驱动器不是 NTFS（例如 exFAT 或 FAT32）。模组和自定义驾驶员会复制到游戏中，因此会占用额外空间。模组管理器在兼容模式下无法处理含代码的模组，请手动安装。", "遊戲所在的磁碟機不是 NTFS（例如 exFAT 或 FAT32）。模組和自訂駕駛員會複製到遊戲中，因此會佔用額外空間。模組管理器在相容模式下無法處理含程式碼的模組，請手動安裝。", "ゲームがNTFSではないドライブ（exFATやFAT32など）にあります。MODとカスタムパイロットはゲームにコピーされるため、その分の空き容量を使います。互換モードでは、MODマネージャーはコード入りMODを扱えません。手動でインストールしてください。", "게임이 exFAT나 FAT32처럼 NTFS가 아닌 드라이브에 있습니다. 모드와 커스텀 파일럿은 게임에 복사되므로 공간을 더 차지합니다. 호환 모드에서는 모드 관리자가 코드 포함 모드를 처리할 수 없습니다. 직접 설치하세요.",
        "Tu juego está en una unidad que no es NTFS, como exFAT o FAT32. Los mods y los pilotos personalizados se copian al juego, así que ocupan espacio adicional. El gestor de mods no puede gestionar mods con código en modo de compatibilidad. Instálalos a mano.", "Игра находится на диске не с NTFS, например с exFAT или FAT32. Моды и свои пилоты копируются в игру, поэтому занимают дополнительное место. В режиме совместимости менеджер модов не работает с модами с кодом. Установите их вручную.", "Seu jogo está em uma unidade que não é NTFS, como exFAT ou FAT32. Os mods e os pilotos personalizados são copiados para o jogo, então ocupam espaço extra. O gerenciador de mods não consegue lidar com mods com código no modo de compatibilidade. Instale-os manualmente.", "Το παιχνίδι βρίσκεται σε μονάδα που δεν είναι NTFS, όπως exFAT ή FAT32. Τα mod και οι προσαρμοσμένοι πιλότοι αντιγράφονται στο παιχνίδι, οπότε πιάνουν επιπλέον χώρο. Ο διαχειριστής mod δεν μπορεί να χειριστεί mod με κώδικα στη λειτουργία συμβατότητας. Εγκαταστήστε τα χειροκίνητα.",
        "Dein Spiel liegt auf einem Laufwerk ohne NTFS, etwa mit exFAT oder FAT32. Mods und eigene Piloten werden ins Spiel kopiert und belegen daher zusätzlichen Speicherplatz. Im Kompatibilitätsmodus kann der Mod-Manager keine Mods mit Code verwalten. Installiere sie von Hand.", "Votre jeu est sur un lecteur qui n'est pas en NTFS, par exemple en exFAT ou FAT32. Les mods et les pilotes personnalisés sont copiés dans le jeu et prennent donc de la place en plus. Le gestionnaire de mods ne peut pas gérer les mods avec code en mode de compatibilité. Installez-les à la main.", "Votre jeu est sur un lecteur qui n'est pas en NTFS, par exemple en exFAT ou FAT32. Les mods et les pilotes personnalisés sont copiés dans le jeu et prennent donc de la place en plus. Le gestionnaire de mods ne peut pas gérer les mods avec code en mode de compatibilité. Installez-les à la main.", "Gra znajduje się na dysku innym niż NTFS, na przykład exFAT lub FAT32. Mody i własni piloci są kopiowani do gry, więc zajmują dodatkowe miejsce. W trybie zgodności menedżer modów nie obsługuje modów z kodem. Zainstaluj je ręcznie.", "Гра міститься на диску не з NTFS, наприклад exFAT або FAT32. Моди та власні пілоти копіюються в гру, тому займають додаткове місце. У режимі сумісності менеджер модів не працює з модами з кодом. Установіть їх вручну.";
    code_mods_need_ntfs: "The mod manager can't handle mods with code on a drive that isn't NTFS. Install them by hand.", "模组管理器无法处理非 NTFS 驱动器上含代码的模组，请手动安装。", "模組管理器無法處理非 NTFS 磁碟機上含程式碼的模組，請手動安裝。", "NTFSではないドライブでは、MODマネージャーはコード入りMODを扱えません。手動でインストールしてください。", "NTFS가 아닌 드라이브에서는 모드 관리자가 코드 포함 모드를 처리할 수 없습니다. 직접 설치하세요.", "El gestor de mods no puede gestionar mods con código en una unidad que no es NTFS. Instálalos a mano.", "Менеджер модов не работает с модами с кодом на диске не с NTFS. Установите их вручную.", "O gerenciador de mods não consegue lidar com mods com código em uma unidade que não é NTFS. Instale-os manualmente.", "Ο διαχειριστής mod δεν μπορεί να χειριστεί mod με κώδικα σε μονάδα που δεν είναι NTFS. Εγκαταστήστε τα χειροκίνητα.", "Der Mod-Manager kann auf einem Laufwerk ohne NTFS keine Mods mit Code verwalten. Installiere sie von Hand.", "Le gestionnaire de mods ne peut pas gérer les mods avec code sur un lecteur qui n'est pas en NTFS. Installez-les à la main.", "Le gestionnaire de mods ne peut pas gérer les mods avec code sur un lecteur qui n'est pas en NTFS. Installez-les à la main.", "Menedżer modów nie obsługuje modów z kodem na dysku innym niż NTFS. Zainstaluj je ręcznie.", "Менеджер модів не працює з модами з кодом на диску не з NTFS. Установіть їх вручну.";
    // Folders in the mod and pilot lists.
    new_folder: "New folder", "新建文件夹", "新增資料夾", "新しいフォルダ", "새 폴더",
        "Carpeta nueva", "Новая папка", "Nova pasta", "Νέος φάκελος", "Neuer Ordner", "Nouveau dossier", "Nouveau dossier", "Nowy folder", "Нова папка";
    new_folder_more: "New folder…", "新建文件夹…", "新增資料夾…", "新しいフォルダ…", "새 폴더…",
        "Carpeta nueva…", "Новая папка…", "Nova pasta…", "Νέος φάκελος…", "Neuer Ordner…", "Nouveau dossier…", "Nouveau dossier…", "Nowy folder…", "Нова папка…";
    new_folder_hover: "Make an empty folder. To fill one, right-click selected mods.", "新建一个空文件夹。要放入模组，请右键单击选中的模组。", "新增一個空資料夾。要放入模組，請以右鍵按一下選取的模組。", "空のフォルダを作ります。MODを入れるには、選択したMODを右クリックします。", "빈 폴더를 만듭니다. 모드를 넣으려면 선택한 모드를 마우스 오른쪽 버튼으로 클릭하세요.",
        "Crea una carpeta vacía. Para llenarla, haz clic derecho en los mods seleccionados.", "Создать пустую папку. Чтобы наполнить её, щёлкните правой кнопкой по выбранным модам.", "Cria uma pasta vazia. Para enchê-la, clique com o botão direito nos mods selecionados.", "Δημιουργεί έναν κενό φάκελο. Για να τον γεμίσετε, κάντε δεξί κλικ στα επιλεγμένα mod.", "Erstellt einen leeren Ordner. Zum Befüllen ausgewählte Mods rechtsklicken.", "Crée un dossier vide. Pour le remplir, faites un clic droit sur les mods sélectionnés.", "Crée un dossier vide. Pour le remplir, faites un clic droit sur les mods sélectionnés.", "Tworzy pusty folder. Aby go zapełnić, kliknij prawym przyciskiem zaznaczone mody.", "Створити порожню папку. Щоб наповнити її, клацніть правою кнопкою на вибраних модах.";
    new_pilot_folder_hover: "Make an empty folder. To fill one, right-click selected pilots.", "新建一个空文件夹。要放入驾驶员，请右键单击选中的驾驶员。", "新增一個空資料夾。要放入駕駛員，請以右鍵按一下選取的駕駛員。", "空のフォルダを作ります。パイロットを入れるには、選択したパイロットを右クリックします。", "빈 폴더를 만듭니다. 파일럿을 넣으려면 선택한 파일럿을 마우스 오른쪽 버튼으로 클릭하세요.",
        "Crea una carpeta vacía. Para llenarla, haz clic derecho en los pilotos seleccionados.", "Создать пустую папку. Чтобы наполнить её, щёлкните правой кнопкой по выбранным пилотам.", "Cria uma pasta vazia. Para enchê-la, clique com o botão direito nos pilotos selecionados.", "Δημιουργεί έναν κενό φάκελο. Για να τον γεμίσετε, κάντε δεξί κλικ στους επιλεγμένους πιλότους.", "Erstellt einen leeren Ordner. Zum Befüllen ausgewählte Piloten rechtsklicken.", "Crée un dossier vide. Pour le remplir, faites un clic droit sur les pilotes sélectionnés.", "Crée un dossier vide. Pour le remplir, faites un clic droit sur les pilotes sélectionnés.", "Tworzy pusty folder. Aby go zapełnić, kliknij prawym przyciskiem zaznaczonych pilotów.", "Створити порожню папку. Щоб наповнити її, клацніть правою кнопкою на вибраних пілотах.";
    auto_categorize: "Auto categorize", "自动分类", "自動分類", "自動分類", "자동 분류",
        "Categorizar solo", "Разложить по типам", "Categorizar", "Αυτόματη ταξινόμηση", "Automatisch sortieren", "Trier par type", "Classer par type", "Posortuj według typu", "Розкласти за типами";
    auto_categorize_hover: "Sort mods that are in no folder into folders by what they contain.", "按内容将不在任何文件夹中的模组归入文件夹。", "依內容將不在任何資料夾中的模組歸入資料夾。", "フォルダに入っていないMODを中身ごとに分類します。", "폴더에 없는 모드를 내용에 따라 폴더로 분류합니다.",
        "Ordena en carpetas, según su contenido, los mods que no están en ninguna.", "Разложить моды без папки по папкам по их содержимому.", "Organiza em pastas, pelo conteúdo, os mods que não estão em nenhuma.", "Ταξινομεί σε φακέλους, ανάλογα με το περιεχόμενο, τα mod που δεν είναι σε κανέναν.", "Sortiert Mods ohne Ordner nach ihrem Inhalt in Ordner.", "Range les mods sans dossier selon leur contenu.", "Range les mods sans dossier selon leur contenu.", "Układa w folderach według zawartości mody, które nie są w żadnym.", "Розкладає моди без папки по папках за їхнім вмістом.";
    move_to_folder: "Move to folder", "移动到文件夹", "移至資料夾", "フォルダに移動", "폴더로 이동",
        "Mover a carpeta", "Переместить в папку", "Mover para pasta", "Μετακίνηση σε φάκελο", "In Ordner verschieben", "Déplacer vers un dossier", "Déplacer vers un dossier", "Przenieś do folderu", "Перемістити в папку";
    no_folder: "No folder", "不放入文件夹", "不放入資料夾", "フォルダなし", "폴더 없음",
        "Sin carpeta", "Без папки", "Sem pasta", "Χωρίς φάκελο", "Kein Ordner", "Aucun dossier", "Aucun dossier", "Bez folderu", "Без папки";
    member_follows: "A collection's member stays with its collection. Move the collection's row instead.", "合集成员跟随合集。请移动合集所在的行。", "合集成員會跟著合集。請移動合集所在的列。", "コレクションのメンバーはコレクションと一緒に動きます。コレクションの行を移動してください。", "컬렉션 구성원은 컬렉션을 따라갑니다. 컬렉션 행을 이동하세요.",
        "Un miembro de una colección va con ella. Mueve la fila de la colección.", "Участник коллекции остаётся с ней. Переместите строку коллекции.", "Um membro fica com a coleção. Mova a linha da coleção.", "Το μέλος μιας συλλογής μένει μαζί της. Μετακινήστε τη γραμμή της συλλογής.", "Ein Mitglied bleibt bei seiner Sammlung. Verschieben Sie die Zeile der Sammlung.", "Un membre reste avec sa collection. Déplacez plutôt la ligne de la collection.", "Un membre reste avec sa collection. Déplacez plutôt la ligne de la collection.", "Element kolekcji zostaje przy niej. Przenieś wiersz kolekcji.", "Учасник колекції лишається з нею. Перемістіть рядок колекції.";
    delete_folder_more: "Delete folder…", "删除文件夹…", "刪除資料夾…", "フォルダを削除…", "폴더 삭제…",
        "Eliminar carpeta…", "Удалить папку…", "Excluir pasta…", "Διαγραφή φακέλου…", "Ordner löschen…", "Supprimer le dossier…", "Supprimer le dossier…", "Usuń folder…", "Видалити папку…";
    folder_mods_stay: "Its mods stay installed, in no folder.", "其中的模组仍保持安装，但不在任何文件夹中。", "其中的模組仍保持安裝，但不在任何資料夾中。", "中のMODはインストールされたまま、フォルダなしになります。", "안의 모드는 설치된 채 폴더 없이 남습니다.",
        "Sus mods siguen instalados, sin carpeta.", "Моды останутся установленными, без папки.", "Os mods continuam instalados, sem pasta.", "Τα mod του μένουν εγκατεστημένα, χωρίς φάκελο.", "Die Mods bleiben installiert, ohne Ordner.", "Ses mods restent installés, sans dossier.", "Ses mods restent installés, sans dossier.", "Jego mody zostaną zainstalowane, bez folderu.", "Моди лишаться встановленими, без папки.";
    folder_pilots_stay: "Its pilots stay in the library, in no folder.", "其中的驾驶员仍保留在库中，但不在任何文件夹中。", "其中的駕駛員仍保留在媒體庫中，但不在任何資料夾中。", "中のパイロットはライブラリに残り、フォルダなしになります。", "안의 파일럿은 라이브러리에 폴더 없이 남습니다.",
        "Sus pilotos siguen en la biblioteca, sin carpeta.", "Пилоты останутся в библиотеке, без папки.", "Os pilotos continuam na biblioteca, sem pasta.", "Οι πιλότοι του μένουν στη βιβλιοθήκη, χωρίς φάκελο.", "Die Piloten bleiben in der Bibliothek, ohne Ordner.", "Ses pilotes restent dans la bibliothèque, sans dossier.", "Ses pilotes restent dans la bibliothèque, sans dossier.", "Jego piloci zostaną w bibliotece, bez folderu.", "Пілоти лишаться в бібліотеці, без папки.";
    folder_name: "Folder name", "文件夹名称", "資料夾名稱", "フォルダ名", "폴더 이름",
        "Nombre de la carpeta", "Имя папки", "Nome da pasta", "Όνομα φακέλου", "Ordnername", "Nom du dossier", "Nom du dossier", "Nazwa folderu", "Назва папки";
    folder_exists: "There is already a folder with that name.", "已存在同名的文件夹。", "已有同名的資料夾。", "同じ名前のフォルダがあります。", "같은 이름의 폴더가 이미 있습니다.",
        "Ya hay una carpeta con ese nombre.", "Папка с таким именем уже есть.", "Já existe uma pasta com esse nome.", "Υπάρχει ήδη φάκελος με αυτό το όνομα.", "Es gibt schon einen Ordner mit diesem Namen.", "Un dossier porte déjà ce nom.", "Un dossier porte déjà ce nom.", "Folder o tej nazwie już istnieje.", "Папка з такою назвою вже є.";
    nothing_to_categorize: "No mods to sort: each one is in a folder or could not be read.", "没有可分类的模组：它们都已在文件夹中或无法读取。", "沒有可分類的模組：它們都已在資料夾中或無法讀取。", "分類するMODがありません。すべてフォルダ内にあるか、読み込めません。", "분류할 모드가 없습니다. 모두 폴더에 있거나 읽을 수 없습니다.",
        "No hay mods que ordenar: todos están en una carpeta o no se pudieron leer.", "Нечего раскладывать: все моды уже в папках или не читаются.", "Não há mods para organizar: todos estão em uma pasta ou não puderam ser lidos.", "Δεν υπάρχουν mod για ταξινόμηση: όλα είναι σε φάκελο ή δεν διαβάζονται.", "Nichts zu sortieren: Jeder Mod ist in einem Ordner oder nicht lesbar.", "Aucun mod à ranger : chacun est dans un dossier ou illisible.", "Aucun mod à classer : chacun est dans un dossier ou illisible.", "Nie ma czego układać: każdy mod jest w folderze lub nie da się go odczytać.", "Немає чого розкладати: кожен мод уже в папці або не читається.";
    filed_stay: "Mods that are already in a folder stay where they are.", "已在文件夹中的模组保持原位。", "已在資料夾中的模組保持原位。", "すでにフォルダにあるMODはそのままです。", "이미 폴더에 있는 모드는 그대로 둡니다.",
        "Los mods que ya están en una carpeta no se mueven.", "Моды, уже лежащие в папках, останутся на месте.", "Os mods que já estão em uma pasta ficam onde estão.", "Τα mod που είναι ήδη σε φάκελο μένουν εκεί.", "Mods, die schon in einem Ordner sind, bleiben dort.", "Les mods déjà dans un dossier ne bougent pas.", "Les mods déjà dans un dossier ne bougent pas.", "Mody, które są już w folderze, zostają na miejscu.", "Моди, що вже в папках, лишаються на місці.";
    move_: "Move", "移动", "移動", "移動", "이동",
        "Mover", "Переместить", "Mover", "Μετακίνηση", "Verschieben", "Déplacer", "Déplacer", "Przenieś", "Перемістити";
    folder_guns: "Guns", "枪械", "槍械", "銃", "총기",
        "Armas", "Орудия", "Armas", "Όπλα", "Waffen", "Armes", "Armes", "Broń", "Зброя";
    folder_shields: "Shields", "护盾", "護盾", "シールド", "방패",
        "Escudos", "Щиты", "Escudos", "Ασπίδες", "Schilde", "Boucliers", "Boucliers", "Tarcze", "Щити";
    folder_racks: "Racks", "挂架", "掛架", "ラック", "랙",
        "Soportes", "Пусковые", "Suportes", "Βάσεις", "Racks", "Racks", "Supports", "Wyrzutnie", "Пускові";
    folder_machines: "Machines", "机体", "機體", "機体", "기체",
        "Máquinas", "Машины", "Máquinas", "Μηχανές", "Maschinen", "Machines", "Machines", "Maszyny", "Машини";
    folder_fcs: "Aim profiles", "瞄准配置", "瞄準設定", "照準プロファイル", "조준 프로필",
        "Perfiles de puntería", "Профили прицела", "Perfis de mira", "Προφίλ σκόπευσης", "Zielprofile", "Profils de visée", "Profils de visée", "Profile celowania", "Профілі прицілу";
    folder_beta: "Beta", "Beta", "Beta", "Beta", "Beta",
        "Beta", "Beta", "Beta", "Beta", "Beta", "Beta", "Beta", "Beta", "Beta";
    folder_pilots: "Pilots", "驾驶员", "駕駛員", "パイロット", "파일럿",
        "Pilotos", "Пилоты", "Pilotos", "Πιλότοι", "Piloten", "Pilotes", "Pilotes", "Piloci", "Пілоти";
    folder_strain: "Strain", "负荷", "負荷", "負荷", "부하",
        "Esfuerzo", "Нагрузка", "Esforço", "Καταπόνηση", "Belastung", "Contrainte", "Contrainte", "Obciążenie", "Навантаження";
    folder_research: "Research", "研发", "研發", "研究", "연구",
        "Investigación", "Исследования", "Pesquisa", "Έρευνα", "Forschung", "Recherche", "Recherche", "Badania", "Дослідження";
    folder_mixed: "Mixed", "混合", "混合", "混合", "혼합",
        "Variados", "Смешанные", "Mistos", "Μικτά", "Gemischt", "Mixtes", "Mixtes", "Mieszane", "Змішані";
    folder_packages: "Packages", "整合包", "整合包", "パッケージ", "패키지",
        "Paquetes", "Пакеты", "Pacotes", "Πακέτα", "Pakete", "Packs", "Packs", "Paczki", "Пакети";
    folder_other: "Other", "其他", "其他", "その他", "기타",
        "Otros", "Прочее", "Outros", "Άλλα", "Sonstiges", "Autres", "Autres", "Inne", "Інше";
}

filled! {
    remove_file_q(file: &str): "Remove {file} from the mod?", "从模组中移除 {file}？", "從模組中移除 {file}？", "{file} をMODから削除しますか？", "모드에서 {file}을(를) 제거할까요?",
        "¿Quitar {file} del mod?", "Убрать {file} из мода?", "Remover {file} do mod?", "Αφαίρεση του {file} από το mod;",
        "{file} aus der Mod entfernen?", "Retirer {file} du mod ?", "Retirer {file} du mod ?", "Usunąć {file} z moda?", "Прибрати {file} з мода?";
    tree_still_unlocks(n: usize): "Items that this research tree unlocks: {n}. Clear their research first, then remove the tree.", "由此研究树解锁的物品：{n}。请先清除它们的研究设置，再移除研究树。", "由此研究樹解鎖的物品：{n}。請先清除它們的研究設定，再移除研究樹。", "この研究ツリーで解放されるアイテム：{n}。先にそれらの研究設定を外してから、ツリーを削除してください。", "이 연구 트리가 해금하는 항목: {n}. 먼저 해당 항목의 연구 설정을 지운 다음 트리를 제거하세요.",
        "Objetos que este árbol de investigación desbloquea: {n}. Quita primero su investigación y luego el árbol.", "Предметы, которые открывает это дерево исследований: {n}. Сначала уберите у них исследование, затем удаляйте дерево.", "Itens que esta árvore de pesquisa desbloqueia: {n}. Remova a pesquisa deles primeiro e depois a árvore.", "Αντικείμενα που ξεκλειδώνει αυτό το δέντρο έρευνας: {n}. Αφαιρέστε πρώτα την έρευνά τους και μετά το δέντρο.",
        "Gegenstände, die dieser Forschungsbaum freischaltet: {n}. Entferne zuerst ihre Forschung, dann den Baum.", "Objets que cet arbre de recherche débloque : {n}. Retirez d'abord leur recherche, puis l'arbre.", "Objets que cet arbre de recherche débloque : {n}. Retirez d'abord leur recherche, puis l'arbre.", "Przedmioty odblokowywane przez to drzewo badań: {n}. Najpierw usuń ich badania, a potem drzewo.", "Предмети, які відкриває це дерево досліджень: {n}. Спочатку приберіть у них дослідження, потім видаляйте дерево.";
    copying_pilots(done: usize, total: usize): "Copying pilots… {done} of {total}", "正在复制驾驶员… {done}/{total}", "正在複製駕駛員… {done}/{total}", "パイロットをコピーしています… {done}/{total}", "파일럿 복사 중… {done}/{total}", "Copiando pilotos… {done} de {total}", "Копируем пилотов… {done} из {total}", "Copiando pilotos… {done} de {total}", "Αντιγραφή πιλότων… {done} από {total}", "Piloten werden kopiert… {done} von {total}", "Copie des pilotes… {done} sur {total}", "Copie des pilotes… {done} sur {total}", "Kopiowanie pilotów… {done} z {total}", "Копіюємо пілотів… {done} з {total}";
    removing_pilots(done: usize, total: usize): "Removing pilots… {done} of {total}", "正在移除驾驶员… {done}/{total}", "正在移除駕駛員… {done}/{total}", "パイロットを取り除いています… {done}/{total}", "파일럿 제거 중… {done}/{total}", "Quitando pilotos… {done} de {total}", "Убираем пилотов… {done} из {total}", "Removendo pilotos… {done} de {total}", "Αφαίρεση πιλότων… {done} από {total}", "Piloten werden entfernt… {done} von {total}", "Retrait des pilotes… {done} sur {total}", "Retrait des pilotes… {done} sur {total}", "Usuwanie pilotów… {done} z {total}", "Прибираємо пілотів… {done} з {total}";
    delete_counts(mods: usize, pilots: usize, files: usize, decals: usize): "Mods: {mods} · Pilots: {pilots} · User files: {files} · Decals: {decals}", "模组：{mods} · 驾驶员：{pilots} · 用户文件：{files} · 贴花：{decals}", "模組：{mods} · 駕駛員：{pilots} · 使用者檔案：{files} · 貼花：{decals}", "MOD：{mods} · パイロット：{pilots} · ユーザーファイル：{files} · デカール：{decals}", "모드: {mods} · 파일럿: {pilots} · 사용자 파일: {files} · 데칼: {decals}",
        "Mods: {mods} · Pilotos: {pilots} · Archivos de usuario: {files} · Calcomanías: {decals}", "Моды: {mods} · Пилоты: {pilots} · Файлы пользователя: {files} · Декали: {decals}", "Mods: {mods} · Pilotos: {pilots} · Arquivos do usuário: {files} · Decalques: {decals}", "Mod: {mods} · Πιλότοι: {pilots} · Αρχεία χρήστη: {files} · Decal: {decals}",
        "Mods: {mods} · Piloten: {pilots} · Benutzerdateien: {files} · Abziehbilder: {decals}", "Mods : {mods} · Pilotes : {pilots} · Fichiers utilisateur : {files} · Décalcomanies : {decals}", "Mods : {mods} · Pilotes : {pilots} · Fichiers utilisateur : {files} · Décalques : {decals}", "Mody: {mods} · Piloci: {pilots} · Pliki użytkownika: {files} · Kalkomanie: {decals}", "Моди: {mods} · Пілоти: {pilots} · Файли користувача: {files} · Декалі: {decals}";
    link_speed_replaced(value: &str): "Your shots fly at {value}, set under Projectile. AI wingmen still use this one.", "你的子弹按“弹体”中设置的 {value} 飞行。AI 僚机仍使用此值。", "你的子彈按「彈體」中設定的 {value} 飛行。AI 僚機仍使用此值。", "自機の弾は「弾体」で設定した {value} で飛びます。AI僚機はこちらの値を使います。", "내 탄환은 '발사체'에서 설정한 {value}(으)로 날아갑니다. AI 윙맨은 이 값을 사용합니다.",
        "Tus disparos vuelan a {value}, fijado en Proyectil. Los compañeros de IA siguen usando esta.", "Ваши снаряды летят со скоростью {value} из раздела «Снаряд». Ведомые ИИ берут это значение.", "Seus disparos voam a {value}, definido em Projétil. Os alas da IA ainda usam esta.", "Οι βολές σας πετούν με {value}, από την ενότητα Βλήμα. Οι συμπτεριτές της AI χρησιμοποιούν αυτήν.",
        "Deine Schüsse fliegen mit {value} (unter Projektil). KI-Flügelmänner nutzen weiter diesen Wert.", "Vos tirs volent à {value}, réglé sous Projectile. Les ailiers IA utilisent toujours celle-ci.", "Vos tirs volent à {value}, réglé sous Projectile. Les ailiers IA utilisent toujours celle-ci.", "Twoje pociski lecą z prędkością {value} z sekcji Pocisk. Skrzydłowi SI nadal używają tej.", "Ваші снаряди летять зі швидкістю {value} з розділу «Снаряд». Ведені ШІ беруть це значення.";
    link_missile_speed(value: &str): "Missiles ignore this. Their top speed is {value}, under Projectile.", "导弹不使用此值。其最高速度为“弹体”中的 {value}。", "飛彈不使用此值。其最高速度為「彈體」中的 {value}。", "ミサイルはこの値を使いません。最高速度は「弾体」の {value} です。", "미사일은 이 값을 쓰지 않습니다. 최고 속도는 '발사체'의 {value}입니다.",
        "Los misiles no la usan. Su velocidad máxima es {value}, en Proyectil.", "Ракеты это не используют. Их максимальная скорость — {value}, в разделе «Снаряд».", "Mísseis não usam este valor. A velocidade máxima deles é {value}, em Projétil.", "Οι πύραυλοι το αγνοούν. Η μέγιστη ταχύτητά τους είναι {value}, στην ενότητα Βλήμα.",
        "Raketen nutzen das nicht. Ihre Höchstgeschwindigkeit ist {value}, unter Projektil.", "Les missiles l'ignorent. Leur vitesse maximale est {value}, sous Projectile.", "Les missiles l'ignorent. Leur vitesse maximale est {value}, sous Projectile.", "Rakiety tego nie używają. Ich prędkość maksymalna to {value}, w sekcji Pocisk.", "Ракети це не використовують. Їхня максимальна швидкість — {value}, у розділі «Снаряд».";
    link_also_pierce(value: &str): "Pierce under Projectile is also set: {value}.", "“弹体”中的贯穿也已设置：{value}。", "「彈體」中的貫穿也已設定：{value}。", "「弾体」の貫通も設定されています：{value}。", "'발사체'의 관통도 설정되어 있습니다: {value}.",
        "También hay Perforación en Proyectil: {value}.", "В разделе «Снаряд» тоже задано пробитие: {value}.", "Perfuração em Projétil também está definida: {value}.", "Η διάτρηση στην ενότητα Βλήμα έχει επίσης οριστεί: {value}.",
        "Durchschlag unter Projektil ist ebenfalls gesetzt: {value}.", "La perforation sous Projectile est aussi réglée : {value}.", "La perforation sous Projectile est aussi réglée : {value}.", "Przebicie w sekcji Pocisk też jest ustawione: {value}.", "У розділі «Снаряд» також задано пробиття: {value}.";
    link_also_penetration(value: &str): "Penetration under Firepower is also set: {value}.", "“火力”中的穿透也已设置：{value}。", "「火力」中的穿透也已設定：{value}。", "「火力」の貫通も設定されています：{value}。", "'화력'의 관통도 설정되어 있습니다: {value}.",
        "También hay Penetración en Potencia de fuego: {value}.", "В разделе «Огневая мощь» тоже задано пробитие: {value}.", "Penetração em Poder de fogo também está definida: {value}.", "Η διάτρηση στην Ισχύ πυρός έχει επίσης οριστεί: {value}.",
        "Durchschlag unter Feuerkraft ist ebenfalls gesetzt: {value}.", "La pénétration sous Puissance de feu est aussi réglée : {value}.", "La pénétration sous Puissance de feu est aussi réglée : {value}.", "Penetracja w sekcji Siła ognia też jest ustawiona: {value}.", "У розділі «Вогнева міць» також задано пробиття: {value}.";
    built_on(machine: &str): "Built on the {machine}", "基于 {machine}", "基於 {machine}", "ベース機体：{machine}", "기반 기체: {machine}",
        "Basada en {machine}", "Построена на {machine}", "Baseada em {machine}", "Βασισμένο στο {machine}",
        "Basiert auf {machine}", "Basée sur {machine}", "Basée sur {machine}", "Zbudowana na {machine}", "Побудована на {machine}";
    inherited_value(value: &str): "inherited {value}", "继承：{value}", "繼承：{value}", "継承：{value}", "상속: {value}",
        "heredado {value}", "унаследовано: {value}", "herdado {value}", "κληρονομημένο {value}",
        "geerbt {value}", "hérité {value}", "hérité {value}", "dziedziczone {value}", "успадковано: {value}";
    old_custom_tsf(version: &str, since: &str): "The game is {version}. These settings need {since} or newer.", "当前游戏为 {version}。这些设置需要 {since} 或更新版本。", "目前遊戲為 {version}。這些設定需要 {since} 或更新版本。", "ゲームは {version} です。これらの設定には {since} 以降が必要です。", "게임은 {version}입니다. 이 설정에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Estos ajustes necesitan {since} o superior.", "Версия игры {version}. Этим настройкам нужна {since} или новее.", "O jogo é {version}. Estas configurações precisam de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Αυτές οι ρυθμίσεις χρειάζονται {since} ή νεότερο.",
        "Das Spiel ist {version}. Diese Einstellungen brauchen {since} oder neuer.", "Le jeu est en {version}. Ces réglages nécessitent {since} ou plus récent.", "Le jeu est en {version}. Ces réglages nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Te ustawienia wymagają {since} lub nowszej.", "Версія гри {version}. Цим налаштуванням потрібна {since} або новіша.";
    old_nozzle_shape(version: &str, since: &str): "The game is {version}. Roll, width and thickness need {since} or newer.", "当前游戏为 {version}。翻滚、宽度和厚度需要 {since} 或更新版本。", "目前遊戲為 {version}。翻滾、寬度和厚度需要 {since} 或更新版本。", "ゲームは {version} です。ロール、幅、厚みには {since} 以降が必要です。", "게임은 {version}입니다. 롤, 너비, 두께에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Alabeo, ancho y grosor necesitan {since} o superior.", "Версия игры {version}. Крену, ширине и толщине нужна {since} или новее.", "O jogo é {version}. Rolagem, largura e espessura precisam de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Η περιστροφή, το πλάτος και το πάχος χρειάζονται {since} ή νεότερο.",
        "Das Spiel ist {version}. Rollen, Breite und Dicke brauchen {since} oder neuer.", "Le jeu est en {version}. Roulis, largeur et épaisseur nécessitent {since} ou plus récent.", "Le jeu est en {version}. Roulis, largeur et épaisseur nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Przechył, szerokość i grubość wymagają {since} lub nowszej.", "Версія гри {version}. Крену, ширині й товщині потрібна {since} або новіша.";
    needs_version(since: &str): "Needs game {since} or newer.", "需要游戏 {since} 或更新版本。", "需要遊戲 {since} 或更新版本。", "ゲーム {since} 以降が必要です。", "게임 {since} 이상이 필요합니다.",
        "Necesita el juego {since} o superior.", "Нужна игра {since} или новее.", "Precisa do jogo {since} ou mais novo.", "Χρειάζεται παιχνίδι {since} ή νεότερο.",
        "Benötigt Spiel {since} oder neuer.", "Nécessite le jeu {since} ou plus récent.", "Nécessite le jeu {since} ou plus récent.", "Wymaga gry {since} lub nowszej.", "Потрібна гра {since} або новіша.";
    scripts_on(n: usize): "{n} on", "已开启 {n} 个", "已開啟 {n} 個", "{n} 件オン", "{n}개 켜짐",
        "{n} activados", "Включено: {n}", "{n} ativados", "{n} ενεργά",
        "{n} an", "{n} activés", "{n} activés", "Włączone: {n}", "Увімкнено: {n}";
    script_dialog_title(name: &str): "Let {name} run code?", "允许 {name} 运行代码吗？", "要允許 {name} 執行程式碼嗎？", "{name} にコードの実行を許可しますか？", "{name}의 코드 실행을 허용할까요?",
        "¿Permitir que {name} ejecute código?", "Разрешить {name} выполнять код?", "Permitir que {name} execute código?", "Να επιτραπεί στο {name} να εκτελεί κώδικα;",
        "{name} Code ausführen lassen?", "Laisser {name} exécuter du code ?", "Laisser {name} exécuter du code?", "Pozwolić {name} uruchamiać kod?", "Дозволити {name} виконувати код?";
    tab_user_files(on: usize, n: usize): "User files ({on}/{n})", "用户文件 ({on}/{n})", "使用者檔案 ({on}/{n})", "ユーザーファイル ({on}/{n})", "사용자 파일 ({on}/{n})",
        "Archivos de usuario ({on}/{n})", "Файлы пользователя ({on}/{n})", "Arquivos do usuário ({on}/{n})", "Αρχεία χρήστη ({on}/{n})",
        "Benutzerdateien ({on}/{n})", "Fichiers perso ({on}/{n})", "Fichiers perso ({on}/{n})", "Pliki użytkownika ({on}/{n})", "Файли користувача ({on}/{n})";
    mp_must_match(n: usize): "Mods that must match the other players: {n}", "需要与其他玩家一致的模组：{n}", "需要與其他玩家一致的模組：{n}", "他のプレイヤーと一致が必要なMOD: {n}", "다른 플레이어와 일치해야 하는 모드: {n}",
        "Mods que deben coincidir con los demás jugadores: {n}", "Модов, которые должны совпадать у игроков: {n}", "Mods que precisam coincidir com os outros jogadores: {n}", "Mod που πρέπει να ταιριάζουν με τους άλλους παίκτες: {n}",
        "Mods, die mit den anderen Spielern übereinstimmen müssen: {n}", "Mods qui doivent correspondre aux autres joueurs : {n}", "Mods qui doivent correspondre aux autres joueurs : {n}", "Mody, które muszą się zgadzać z innymi graczami: {n}", "Модів, що мають збігатися з іншими гравцями: {n}";
    mp_differences(n: usize): "Differences from the pasted list: {n}", "与粘贴列表的差异：{n}", "與貼上清單的差異：{n}", "貼り付けたリストとの違い: {n}", "붙여넣은 목록과의 차이: {n}",
        "Diferencias con la lista pegada: {n}", "Отличий от вставленного списка: {n}", "Diferenças em relação à lista colada: {n}", "Διαφορές από την επικολλημένη λίστα: {n}",
        "Unterschiede zur eingefügten Liste: {n}", "Différences avec la liste collée : {n}", "Différences avec la liste collée : {n}", "Różnice względem wklejonej listy: {n}", "Відмінностей від вставленого списку: {n}";
    mp_and_more(first: &str, n: usize): "{first}, +{n} more", "{first}，另有 {n} 个", "{first}，另有 {n} 個", "{first} ほか {n} 件", "{first} 외 {n}개",
        "{first}, +{n} más", "{first}, ещё +{n}", "{first}, +{n} mais", "{first}, +{n} ακόμη",
        "{first}, +{n} weitere", "{first}, +{n} autres", "{first}, +{n} autres", "{first}, +{n} więcej", "{first}, ще +{n}";
    mp_only_yours_group(n: usize): "Only on your PC ({n})", "仅影响自己（{n}）", "僅影響自己（{n}）", "自分だけに反映（{n}）", "나에게만 적용 ({n})",
        "Solo en tu PC ({n})", "Только на вашем ПК ({n})", "Só no seu PC ({n})", "Μόνο στον υπολογιστή σας ({n})",
        "Nur auf deinem PC ({n})", "Uniquement sur votre PC ({n})", "Uniquement sur votre PC ({n})", "Tylko na twoim PC ({n})", "Лише на вашому ПК ({n})";
    mp_off_group(n: usize): "Off ({n})", "已关闭（{n}）", "已關閉（{n}）", "オフ（{n}）", "꺼짐 ({n})",
        "Desactivados ({n})", "Выключены ({n})", "Desativados ({n})", "Ανενεργά ({n})",
        "Aus ({n})", "Désactivés ({n})", "Désactivés ({n})", "Wyłączone ({n})", "Вимкнені ({n})";
    mp_get_version(version: &str): "get {version}", "获取 {version}", "取得 {version}", "{version} を入手", "{version} 받기",
        "consigue la {version}", "получите {version}", "pegue a {version}", "αποκτήστε την {version}",
        "{version} besorgen", "obtenez la {version}", "obtenez la {version}", "zdobądź {version}", "отримайте {version}";
    mp_wrong_game(name: &str, made: &str): "{name} was made for game {made}. The game will skip it.", "{name} 是为游戏 {made} 制作的，游戏会跳过它。", "{name} 是為遊戲 {made} 製作的，遊戲會略過它。", "{name} はゲーム {made} 向けです。ゲームは読み込みません。", "{name}은(는) 게임 {made}용입니다. 게임이 건너뜁니다.",
        "{name} se hizo para el juego {made}. El juego lo omitirá.", "{name} сделан для игры {made}. Игра его пропустит.", "{name} foi feito para o jogo {made}. O jogo vai ignorá-lo.", "Το {name} φτιάχτηκε για το παιχνίδι {made}. Το παιχνίδι θα το παραλείψει.",
        "{name} wurde für Spiel {made} erstellt. Das Spiel überspringt ihn.", "{name} a été créé pour le jeu {made}. Le jeu l'ignorera.", "{name} a été créé pour le jeu {made}. Le jeu l'ignorera.", "{name} powstał dla gry {made}. Gra go pominie.", "{name} створено для гри {made}. Гра його пропустить.";
    mp_missing_need(name: &str, needs: &str): "{name} needs {needs}, which will not load. The game will skip it.", "{name} 需要 {needs}，但它不会加载。游戏会跳过该模组。", "{name} 需要 {needs}，但它不會載入。遊戲會略過該模組。", "{name} に必要な {needs} が読み込まれないため、ゲームはスキップします。", "{name}에 필요한 {needs}이(가) 로드되지 않아 게임이 건너뜁니다.",
        "{name} necesita {needs}, que no se cargará. El juego lo omitirá.", "{name} требует {needs}, который не загрузится. Игра его пропустит.", "{name} precisa de {needs}, que não vai carregar. O jogo vai ignorá-lo.", "Το {name} χρειάζεται το {needs}, που δεν θα φορτώσει. Το παιχνίδι θα το παραλείψει.",
        "{name} benötigt {needs}, das nicht geladen wird. Das Spiel überspringt ihn.", "{name} a besoin de {needs}, qui ne se chargera pas. Le jeu l'ignorera.", "{name} a besoin de {needs}, qui ne se chargera pas. Le jeu l'ignorera.", "{name} wymaga {needs}, który się nie wczyta. Gra go pominie.", "{name} потребує {needs}, який не завантажиться. Гра його пропустить.";
    mp_duplicate(id: &str): "Two mods in your mods folder have the id {id}. Only one of them is used.", "模组文件夹中有两个 id 为 {id} 的模组，只会使用其中一个。", "模組資料夾中有兩個 id 為 {id} 的模組，只會使用其中一個。", "MODフォルダーに id {id} のMODが2つあります。使われるのは片方だけです。", "모드 폴더에 id가 {id}인 모드가 두 개 있습니다. 하나만 사용됩니다.",
        "Dos mods de tu carpeta de mods tienen el id {id}. Solo se usa uno.", "У двух модов в вашей папке модов id {id}. Используется только один.", "Dois mods na sua pasta de mods têm o id {id}. Só um é usado.", "Δύο mod στον φάκελο mod σας έχουν το id {id}. Χρησιμοποιείται μόνο το ένα.",
        "Zwei Mods in deinem Mod-Ordner haben die ID {id}. Nur einer wird verwendet.", "Deux mods de votre dossier ont l'id {id}. Un seul est utilisé.", "Deux mods de votre dossier ont l'id {id}. Un seul est utilisé.", "Dwa mody w twoim folderze modów mają id {id}. Używany jest tylko jeden.", "Два моди у вашій теці модів мають id {id}. Використовується лише один.";
    mp_not_ticked(name: &str): "{name} is not ticked in the game's MODS menu. Tick it there and restart the game.", "{name} 未在游戏的 MODS 菜单中勾选。请勾选后重启游戏。", "{name} 未在遊戲的 MODS 選單中勾選。請勾選後重新啟動遊戲。", "{name} はゲームのMODSメニューでチェックされていません。チェックして再起動してください。", "{name}이(가) 게임의 MODS 메뉴에서 체크되어 있지 않습니다. 체크하고 게임을 다시 시작하세요.",
        "{name} no está marcado en el menú MODS del juego. Márcalo ahí y reinicia el juego.", "{name} не отмечен в меню MODS в игре. Отметьте его там и перезапустите игру.", "{name} não está marcado no menu MODS do jogo. Marque-o lá e reinicie o jogo.", "Το {name} δεν είναι επιλεγμένο στο μενού MODS του παιχνιδιού. Επιλέξτε το εκεί και κάντε επανεκκίνηση.",
        "{name} ist im MODS-Menü des Spiels nicht angehakt. Hake ihn dort an und starte das Spiel neu.", "{name} n'est pas coché dans le menu MODS du jeu. Cochez-le et redémarrez le jeu.", "{name} n'est pas coché dans le menu MODS du jeu. Cochez-le et redémarrez le jeu.", "{name} nie jest zaznaczony w menu MODS w grze. Zaznacz go tam i uruchom grę ponownie.", "{name} не позначено в меню MODS у грі. Позначте його там і перезапустіть гру.";
    mp_added_by_hand(name: &str): "{name} is in the game's mods folder but was not added through the manager, so it is not compared. Drop it onto the manager to include it.", "{name} 在游戏的 mods 文件夹中，但不是通过管理器添加的，因此不参与比较。把它拖到管理器上即可纳入。", "{name} 在遊戲的 mods 資料夾中，但不是透過管理員新增的，因此不參與比較。把它拖到管理員上即可納入。", "{name} はゲームの mods フォルダーにありますが、マネージャーで追加していないため比較されません。マネージャーにドロップすると含まれます。", "{name}은(는) 게임의 mods 폴더에 있지만 관리자로 추가하지 않아 비교되지 않습니다. 관리자에 끌어 놓으면 포함됩니다.",
        "{name} está en la carpeta de mods del juego pero no se añadió con el gestor, así que no se compara. Suéltalo en el gestor para incluirlo.", "{name} лежит в папке модов игры, но не добавлен через менеджер, поэтому не сравнивается. Перетащите его в менеджер, чтобы включить.", "{name} está na pasta de mods do jogo, mas não foi adicionado pelo gerenciador, então não é comparado. Solte-o no gerenciador para incluí-lo.", "Το {name} βρίσκεται στον φάκελο mod του παιχνιδιού αλλά δεν προστέθηκε μέσω του διαχειριστή, οπότε δεν συγκρίνεται. Αφήστε το στον διαχειριστή για να συμπεριληφθεί.",
        "{name} liegt im Mod-Ordner des Spiels, wurde aber nicht über den Manager hinzugefügt und wird daher nicht verglichen. Ziehe ihn auf den Manager.", "{name} est dans le dossier mods du jeu mais n'a pas été ajouté par le gestionnaire, il n'est donc pas comparé. Déposez-le dans le gestionnaire.", "{name} est dans le dossier mods du jeu mais n'a pas été ajouté par le gestionnaire, il n'est donc pas comparé. Déposez-le dans le gestionnaire.", "{name} jest w folderze modów gry, ale nie dodano go przez menedżer, więc nie jest porównywany. Upuść go na menedżer, aby go uwzględnić.", "{name} лежить у теці модів гри, але не доданий через менеджер, тому не порівнюється. Перетягніть його в менеджер, щоб урахувати.";
    mp_unreadable(name: &str): "{name} could not be read, so it is not compared.", "无法读取 {name}，因此不参与比较。", "無法讀取 {name}，因此不參與比較。", "{name} を読み込めないため比較されません。", "{name}을(를) 읽을 수 없어 비교되지 않습니다.",
        "No se pudo leer {name}, así que no se compara.", "{name} не удалось прочитать, поэтому он не сравнивается.", "Não foi possível ler {name}, então não é comparado.", "Δεν ήταν δυνατή η ανάγνωση του {name}, οπότε δεν συγκρίνεται.",
        "{name} konnte nicht gelesen werden und wird daher nicht verglichen.", "Impossible de lire {name}, il n'est donc pas comparé.", "Impossible de lire {name}, il n'est donc pas comparé.", "Nie udało się odczytać {name}, więc nie jest porównywany.", "{name} не вдалося прочитати, тому він не порівнюється.";
    mp_order(above: &str, below: &str): "The other player loads {above} above {below}. Both change the same file, and your order differs.", "对方让 {above} 排在 {below} 之上。两者修改同一文件，而你的顺序不同。", "對方讓 {above} 排在 {below} 之上。兩者修改同一檔案，而你的順序不同。", "相手は {above} を {below} より上で読み込みます。同じファイルを変更するのに順序が違います。", "상대는 {above}을(를) {below}보다 위에서 로드합니다. 같은 파일을 바꾸는데 순서가 다릅니다.",
        "El otro jugador carga {above} por encima de {below}. Ambos cambian el mismo archivo y tu orden es distinto.", "Другой игрок загружает {above} выше {below}. Оба меняют один файл, а порядок у вас другой.", "O outro jogador carrega {above} acima de {below}. Os dois mudam o mesmo arquivo, e sua ordem é diferente.", "Ο άλλος παίκτης φορτώνει το {above} πάνω από το {below}. Και τα δύο αλλάζουν το ίδιο αρχείο και η σειρά σας διαφέρει.",
        "Der andere Spieler lädt {above} über {below}. Beide ändern dieselbe Datei, und deine Reihenfolge weicht ab.", "L'autre joueur charge {above} au-dessus de {below}. Les deux changent le même fichier et votre ordre diffère.", "L'autre joueur charge {above} au-dessus de {below}. Les deux changent le même fichier et votre ordre diffère.", "Drugi gracz ładuje {above} nad {below}. Oba zmieniają ten sam plik, a twoja kolejność jest inna.", "Інший гравець завантажує {above} вище за {below}. Обидва змінюють той самий файл, а порядок у вас інший.";
    mp_other_game(theirs: &str, yours: &str): "This list is from game {theirs}. You have {yours}. Both players need the same version.", "该列表来自游戏 {theirs}，你的是 {yours}。双方需要相同版本。", "該清單來自遊戲 {theirs}，你的是 {yours}。雙方需要相同版本。", "このリストはゲーム {theirs} のものです。あなたは {yours} です。同じバージョンが必要です。", "이 목록은 게임 {theirs}의 것이고 내 게임은 {yours}입니다. 같은 버전이 필요합니다.",
        "Esta lista es del juego {theirs}. Tú tienes {yours}. Ambos necesitan la misma versión.", "Этот список от игры {theirs}. У вас {yours}. Обоим нужна одна версия.", "Esta lista é do jogo {theirs}. Você tem {yours}. Os dois precisam da mesma versão.", "Αυτή η λίστα είναι από το παιχνίδι {theirs}. Εσείς έχετε {yours}. Χρειάζεστε και οι δύο την ίδια έκδοση.",
        "Diese Liste stammt von Spiel {theirs}. Du hast {yours}. Beide brauchen dieselbe Version.", "Cette liste vient du jeu {theirs}. Vous avez {yours}. Les deux joueurs doivent avoir la même version.", "Cette liste vient du jeu {theirs}. Vous avez {yours}. Les deux joueurs doivent avoir la même version.", "Ta lista pochodzi z gry {theirs}. Ty masz {yours}. Obaj gracze potrzebują tej samej wersji.", "Цей список від гри {theirs}. У вас {yours}. Обом гравцям потрібна однакова версія.";
    old_game_user_files(v: &str, since: &str): "The game is {v}. Translations and music need {since} or newer.", "游戏版本为 {v}。翻译和音乐需要 {since} 或更新版本。", "遊戲版本為 {v}。翻譯和音樂需要 {since} 或更新版本。", "ゲームは {v} です。翻訳と音楽には {since} 以降が必要です。", "게임은 {v}입니다. 번역과 음악에는 {since} 이상이 필요합니다.",
        "El juego es {v}. Las traducciones y la música necesitan {since} o posterior.", "Версия игры — {v}. Для переводов и музыки нужна {since} или новее.", "O jogo é {v}. Traduções e músicas exigem {since} ou mais recente.", "Το παιχνίδι είναι {v}. Οι μεταφράσεις και η μουσική χρειάζονται {since} ή νεότερη.",
        "Das Spiel ist {v}. Übersetzungen und Musik benötigen {since} oder neuer.", "Le jeu est en {v}. Les traductions et la musique nécessitent {since} ou plus récent.", "Le jeu est en {v}. Les traductions et la musique nécessitent {since} ou plus récent.", "Gra ma wersję {v}. Tłumaczenia i muzyka wymagają {since} lub nowszej.", "Версія гри {v}. Для перекладів і музики потрібна {since} або новіша.";
    delete_translations_q(n: usize): "Delete {n} translations?", "删除 {n} 个翻译文件？", "刪除 {n} 個翻譯檔？", "翻訳ファイルを {n} 件削除しますか？", "번역 {n}개를 삭제할까요?",
        "¿Eliminar traducciones ({n})?", "Удалить переводы ({n})?", "Excluir traduções ({n})?", "Διαγραφή μεταφράσεων ({n});",
        "Übersetzungen löschen ({n})?", "Supprimer des traductions ({n}) ?", "Supprimer des traductions ({n})?", "Usunąć tłumaczenia ({n})?", "Видалити переклади ({n})?";
    delete_translations_menu(n: usize): "Delete {n} translations…", "删除 {n} 个翻译文件…", "刪除 {n} 個翻譯檔…", "翻訳ファイルを {n} 件削除…", "번역 {n}개 삭제…",
        "Eliminar traducciones ({n})…", "Удалить переводы ({n})…", "Excluir traduções ({n})…", "Διαγραφή μεταφράσεων ({n})…",
        "Übersetzungen löschen ({n})…", "Supprimer des traductions ({n})…", "Supprimer des traductions ({n})…", "Usuń tłumaczenia ({n})…", "Видалити переклади ({n})…";
    delete_music_q(n: usize): "Delete {n} songs?", "删除 {n} 首歌曲？", "刪除 {n} 首歌曲？", "曲を {n} 件削除しますか？", "노래 {n}곡을 삭제할까요?",
        "¿Eliminar canciones ({n})?", "Удалить песни ({n})?", "Excluir músicas ({n})?", "Διαγραφή τραγουδιών ({n});",
        "Songs löschen ({n})?", "Supprimer des morceaux ({n}) ?", "Supprimer des morceaux ({n})?", "Usunąć utwory ({n})?", "Видалити пісні ({n})?";
    delete_decals_q(n: usize): "Delete {n} decals?", "删除 {n} 个贴花？", "刪除 {n} 個貼花？", "デカールを {n} 件削除しますか？", "데칼 {n}개를 삭제할까요?", "¿Eliminar calcomanías ({n})?", "Удалить декали ({n})?", "Excluir decalques ({n})?", "Διαγραφή χαλκομανιών ({n});", "Decals löschen ({n})?", "Supprimer des décalcomanies ({n}) ?", "Supprimer des décalques ({n})?", "Usunąć kalkomanie ({n})?", "Видалити декалі ({n})?";
    delete_music_menu(n: usize): "Delete {n} songs…", "删除 {n} 首歌曲…", "刪除 {n} 首歌曲…", "曲を {n} 件削除…", "노래 {n}곡 삭제…",
        "Eliminar canciones ({n})…", "Удалить песни ({n})…", "Excluir músicas ({n})…", "Διαγραφή τραγουδιών ({n})…",
        "Songs löschen ({n})…", "Supprimer des morceaux ({n})…", "Supprimer des morceaux ({n})…", "Usuń utwory ({n})…", "Видалити пісні ({n})…";
    delete_decals_menu(n: usize): "Delete {n} decals…", "删除 {n} 个贴花…", "刪除 {n} 個貼花…", "デカールを {n} 件削除…", "데칼 {n}개 삭제…", "Eliminar calcomanías ({n})…", "Удалить декали ({n})…", "Excluir decalques ({n})…", "Διαγραφή χαλκομανιών ({n})…", "Decals löschen ({n})…", "Supprimer des décalcomanies ({n})…", "Supprimer des décalques ({n})…", "Usuń kalkomanie ({n})…", "Видалити декалі ({n})…";
    translations_in(n: usize): "Translations added to the game: {n}.", "已加入游戏的翻译：{n} 个。", "已加入遊戲的翻譯：{n} 個。", "ゲームに入れた翻訳：{n} 件。", "게임에 추가한 번역: {n}개.",
        "Traducciones añadidas al juego: {n}.", "Переводов добавлено в игру: {n}.", "Traduções adicionadas ao jogo: {n}.", "Μεταφράσεις που προστέθηκαν στο παιχνίδι: {n}.",
        "Zum Spiel hinzugefügte Übersetzungen: {n}.", "Traductions ajoutées au jeu : {n}.", "Traductions ajoutées au jeu : {n}.", "Tłumaczenia dodane do gry: {n}.", "Перекладів додано до гри: {n}.";
    translations_out(n: usize): "Translations taken out of the game: {n}.", "已从游戏中移出的翻译：{n} 个。", "已從遊戲中移出的翻譯：{n} 個。", "ゲームから外した翻訳：{n} 件。", "게임에서 뺀 번역: {n}개.",
        "Traducciones quitadas del juego: {n}.", "Переводов убрано из игры: {n}.", "Traduções retiradas do jogo: {n}.", "Μεταφράσεις που αφαιρέθηκαν από το παιχνίδι: {n}.",
        "Aus dem Spiel entfernte Übersetzungen: {n}.", "Traductions retirées du jeu : {n}.", "Traductions retirées du jeu : {n}.", "Tłumaczenia usunięte z gry: {n}.", "Перекладів прибрано з гри: {n}.";
    deleted_translations(n: usize): "Translations deleted: {n}.", "已删除翻译：{n} 个。", "已刪除翻譯：{n} 個。", "削除した翻訳：{n} 件。", "삭제한 번역: {n}개.",
        "Traducciones eliminadas: {n}.", "Удалено переводов: {n}.", "Traduções excluídas: {n}.", "Μεταφράσεις που διαγράφηκαν: {n}.",
        "Gelöschte Übersetzungen: {n}.", "Traductions supprimées : {n}.", "Traductions supprimées : {n}.", "Usunięte tłumaczenia: {n}.", "Видалено перекладів: {n}.";
    music_in(n: usize): "Songs added to the game: {n}.", "已加入游戏的歌曲：{n} 首。", "已加入遊戲的歌曲：{n} 首。", "ゲームに入れた曲：{n} 曲。", "게임에 추가한 노래: {n}곡.",
        "Canciones añadidas al juego: {n}.", "Песен добавлено в игру: {n}.", "Músicas adicionadas ao jogo: {n}.", "Τραγούδια που προστέθηκαν στο παιχνίδι: {n}.",
        "Zum Spiel hinzugefügte Songs: {n}.", "Morceaux ajoutés au jeu : {n}.", "Morceaux ajoutés au jeu : {n}.", "Utwory dodane do gry: {n}.", "Пісень додано до гри: {n}.";
    decals_in(n: usize): "Decals added to the game: {n}.", "已加入游戏的贴花：{n} 个。", "已加入遊戲的貼花：{n} 個。", "ゲームに入れたデカール：{n} 件。", "게임에 추가한 데칼: {n}개.", "Calcomanías añadidas al juego: {n}.", "Декалей добавлено в игру: {n}.", "Decalques adicionados ao jogo: {n}.", "Χαλκομανίες που προστέθηκαν στο παιχνίδι: {n}.", "Zum Spiel hinzugefügte Decals: {n}.", "Décalcomanies ajoutées au jeu : {n}.", "Décalques ajoutés au jeu : {n}.", "Kalkomanie dodane do gry: {n}.", "Декалей додано до гри: {n}.";
    music_out(n: usize): "Songs taken out of the game: {n}.", "已从游戏中移出的歌曲：{n} 首。", "已從遊戲中移出的歌曲：{n} 首。", "ゲームから外した曲：{n} 曲。", "게임에서 뺀 노래: {n}곡.",
        "Canciones quitadas del juego: {n}.", "Песен убрано из игры: {n}.", "Músicas retiradas do jogo: {n}.", "Τραγούδια που αφαιρέθηκαν από το παιχνίδι: {n}.",
        "Aus dem Spiel entfernte Songs: {n}.", "Morceaux retirés du jeu : {n}.", "Morceaux retirés du jeu : {n}.", "Utwory usunięte z gry: {n}.", "Пісень прибрано з гри: {n}.";
    decals_out(n: usize): "Decals taken out of the game: {n}.", "已从游戏中移出的贴花：{n} 个。", "已從遊戲中移出的貼花：{n} 個。", "ゲームから外したデカール：{n} 件。", "게임에서 뺀 데칼: {n}개.", "Calcomanías quitadas del juego: {n}.", "Декалей убрано из игры: {n}.", "Decalques retirados do jogo: {n}.", "Χαλκομανίες που αφαιρέθηκαν από το παιχνίδι: {n}.", "Aus dem Spiel entfernte Decals: {n}.", "Décalcomanies retirées du jeu : {n}.", "Décalques retirés du jeu : {n}.", "Kalkomanie usunięte z gry: {n}.", "Декалей прибрано з гри: {n}.";
    deleted_music(n: usize): "Songs deleted: {n}.", "已删除歌曲：{n} 首。", "已刪除歌曲：{n} 首。", "削除した曲：{n} 曲。", "삭제한 노래: {n}곡.",
        "Canciones eliminadas: {n}.", "Удалено песен: {n}.", "Músicas excluídas: {n}.", "Τραγούδια που διαγράφηκαν: {n}.",
        "Gelöschte Songs: {n}.", "Morceaux supprimés : {n}.", "Morceaux supprimés : {n}.", "Usunięte utwory: {n}.", "Видалено пісень: {n}.";
    deleted_decals(n: usize): "Decals deleted: {n}.", "已删除贴花：{n} 个。", "已刪除貼花：{n} 個。", "削除したデカール：{n} 件。", "삭제한 데칼: {n}개.", "Calcomanías eliminadas: {n}.", "Удалено декалей: {n}.", "Decalques excluídos: {n}.", "Χαλκομανίες που διαγράφηκαν: {n}.", "Gelöschte Decals: {n}.", "Décalcomanies supprimées : {n}.", "Décalques supprimés : {n}.", "Usunięte kalkomanie: {n}.", "Видалено декалей: {n}.";
    added_translation(name: &str): "Added {name}. Tick it to use it.", "已添加 {name}。勾选后即可使用。", "已新增 {name}。勾選後即可使用。", "{name} を追加しました。使うにはチェックを入れてください。", "{name}을(를) 추가했습니다. 사용하려면 체크하세요.",
        "Se añadió {name}. Márcalo para usarlo.", "Добавлен {name}. Отметьте его, чтобы использовать.", "{name} adicionado. Marque para usar.", "Προστέθηκε το {name}. Επιλέξτε το για χρήση.",
        "{name} hinzugefügt. Anhaken zum Verwenden.", "{name} ajouté. Cochez-le pour l'utiliser.", "{name} ajouté. Cochez-le pour l'utiliser.", "Dodano {name}. Zaznacz, aby używać.", "Додано {name}. Позначте, щоб використовувати.";
    added_music(name: &str): "Added {name} and switched it on.", "已添加 {name} 并启用。", "已新增 {name} 並啟用。", "{name} を追加して有効にしました。", "{name}을(를) 추가하고 켰습니다.",
        "Se añadió {name} y se activó.", "{name} добавлен и включён.", "{name} adicionado e ativado.", "Προστέθηκε το {name} και ενεργοποιήθηκε.",
        "{name} hinzugefügt und aktiviert.", "{name} ajouté et activé.", "{name} ajouté et activé.", "Dodano i włączono {name}.", "Додано й увімкнено {name}.";
    added_music_waiting(name: &str): "Added {name}. It will switch on when the game closes.", "已添加 {name}。游戏关闭后会自动启用。", "已新增 {name}。遊戲關閉後會自動啟用。", "{name} を追加しました。ゲームを閉じると有効になります。", "{name}을(를) 추가했습니다. 게임을 닫으면 켜집니다.",
        "Se añadió {name}. Se activará al cerrar el juego.", "Добавлен {name}. Включится после закрытия игры.", "{name} adicionado. Será ativado quando o jogo fechar.", "Προστέθηκε το {name}. Θα ενεργοποιηθεί όταν κλείσει το παιχνίδι.",
        "{name} hinzugefügt. Wird beim Schließen des Spiels aktiviert.", "{name} ajouté. Il sera activé à la fermeture du jeu.", "{name} ajouté. Il sera activé à la fermeture du jeu.", "Dodano {name}. Włączy się po zamknięciu gry.", "Додано {name}. Увімкнеться після закриття гри.";
    updated_file(name: &str): "Updated {name}.", "已更新 {name}。", "已更新 {name}。", "{name} を更新しました。", "{name}을(를) 업데이트했습니다.",
        "Se actualizó {name}.", "{name} обновлён.", "{name} atualizado.", "Ενημερώθηκε το {name}.",
        "{name} aktualisiert.", "{name} mis à jour.", "{name} mis à jour.", "Zaktualizowano {name}.", "Оновлено {name}.";
    not_a_user_file(path: &dyn Display): "{path}: not a .po, .ogg, .wav, .mp3, .png or .jpg file", "{path}：不是 .po、.ogg、.wav、.mp3、.png 或 .jpg 文件", "{path}：不是 .po、.ogg、.wav、.mp3、.png 或 .jpg 檔案", "{path}：.po、.ogg、.wav、.mp3、.png、.jpg のいずれでもありません", "{path}: .po, .ogg, .wav, .mp3, .png 또는 .jpg 파일이 아닙니다",
        "{path}: no es un archivo .po, .ogg, .wav, .mp3, .png ni .jpg", "{path}: не файл .po, .ogg, .wav, .mp3, .png или .jpg", "{path}: não é um arquivo .po, .ogg, .wav, .mp3, .png ou .jpg", "{path}: δεν είναι αρχείο .po, .ogg, .wav, .mp3, .png ή .jpg",
        "{path}: keine .po-, .ogg-, .wav-, .mp3-, .png- oder .jpg-Datei", "{path} : pas un fichier .po, .ogg, .wav, .mp3, .png ou .jpg", "{path} : pas un fichier .po, .ogg, .wav, .mp3, .png ou .jpg", "{path}: to nie plik .po, .ogg, .wav, .mp3, .png ani .jpg", "{path}: не файл .po, .ogg, .wav, .mp3, .png чи .jpg";
    songs_moved(n: usize, place: &str): "Songs moved to {place}: {n}.", "已移至“{place}”的歌曲：{n} 首。", "已移至「{place}」的歌曲：{n} 首。", "「{place}」に移した曲：{n} 曲。", "{place}(으)로 옮긴 노래: {n}곡.",
        "Canciones movidas a {place}: {n}.", "Песен перемещено в «{place}»: {n}.", "Músicas movidas para {place}: {n}.", "Τραγούδια που μεταφέρθηκαν σε «{place}»: {n}.",
        "Nach {place} verschobene Songs: {n}.", "Morceaux déplacés vers {place} : {n}.", "Morceaux déplacés vers {place} : {n}.", "Utwory przeniesione do „{place}”: {n}.", "Пісень переміщено в «{place}»: {n}.";
    song_already_there(name: &str): "{name} is already in that music folder; rename or remove one", "该音乐文件夹中已有 {name}，请重命名或删除其中一个", "該音樂資料夾中已有 {name}，請重新命名或刪除其中一個", "{name} はその音楽フォルダーにすでにあります。どちらかの名前を変えるか削除してください", "{name}이(가) 해당 음악 폴더에 이미 있습니다. 이름을 바꾸거나 하나를 제거하세요",
        "{name} ya está en esa carpeta de música; renombra o quita uno", "{name} уже есть в той папке с музыкой; переименуйте или удалите один из них", "{name} já está nessa pasta de música; renomeie ou remova um", "Το {name} υπάρχει ήδη σε αυτόν τον φάκελο μουσικής· μετονομάστε ή αφαιρέστε ένα",
        "{name} liegt schon in diesem Musikordner; benenne eine um oder entferne sie", "{name} est déjà dans ce dossier de musique ; renommez-en un ou retirez-le", "{name} est déjà dans ce dossier de musique; renommez-en un ou retirez-le", "{name} jest już w tym folderze muzyki; zmień nazwę lub usuń jeden", "{name} вже є в тій теці з музикою; перейменуйте або приберіть один із них";
    also_ticked(ids: &str): "Also ticked, because they are needed: {ids}.", "因被依赖而一并勾选：{ids}。", "因被相依而一併勾選：{ids}。", "必要なため、次もチェックしました：{ids}。", "필요하므로 함께 체크됨: {ids}.",
        "También marcados porque se necesitan: {ids}.", "Также отмечены, так как они нужны: {ids}.", "Também marcados, porque são necessários: {ids}.", "Επιλέχθηκαν επίσης επειδή χρειάζονται: {ids}.",
        "Ebenfalls angehakt, weil benötigt: {ids}.", "Aussi cochés, car nécessaires : {ids}.", "Aussi cochés, car nécessaires : {ids}.", "Zaznaczono też, bo są potrzebne: {ids}.", "Також позначено, бо вони потрібні: {ids}.";
    also_unticked(ids: &str): "Also unticked, because they need it: {ids}.", "因依赖它而一并取消勾选：{ids}。", "因相依於它而一併取消勾選：{ids}。", "これを必要とするため、次のチェックも外しました：{ids}。", "이 모드가 필요하므로 함께 체크 해제됨: {ids}.",
        "También desmarcados porque lo necesitan: {ids}.", "Также сняты отметки с зависящих от него: {ids}.", "Também desmarcados, porque dependem dele: {ids}.", "Αποεπιλέχθηκαν επίσης επειδή το χρειάζονται: {ids}.",
        "Ebenfalls abgehakt, weil sie ihn brauchen: {ids}.", "Aussi décochés, car ils en dépendent : {ids}.", "Aussi décochés, car ils en dépendent : {ids}.", "Odznaczono też, bo go wymagają: {ids}.", "Також знято позначки з тих, кому він потрібен: {ids}.";
    mod_rivals(names: &str): "Conflicts with: {names}", "与以下模组冲突：{names}", "與以下模組衝突：{names}", "競合しているMOD：{names}", "충돌하는 모드: {names}",
        "En conflicto con: {names}", "Конфликтует с: {names}", "Em conflito com: {names}", "Συγκρούεται με: {names}",
        "Konflikt mit: {names}", "En conflit avec : {names}", "En conflit avec : {names}", "Konflikt z: {names}", "Конфліктує з: {names}";
    mod_needs(ids: &str): "needs: {ids}", "依赖：{ids}", "相依：{ids}", "必要なMOD：{ids}", "필요한 모드: {ids}",
        "necesita: {ids}", "требует: {ids}", "precisa de: {ids}", "χρειάζεται: {ids}",
        "benötigt: {ids}", "nécessite : {ids}", "nécessite : {ids}", "wymaga: {ids}", "потребує: {ids}";
    mod_unmet(ids: &str): "The game will skip this mod. Not installed, not ticked, or skipped too: {ids}", "游戏会跳过此模组。以下模组未安装、未勾选或同样会被跳过：{ids}", "遊戲會略過此模組。以下模組未安裝、未勾選或同樣會被略過：{ids}", "ゲームはこのMODを読み込みません。未導入、未チェック、または同じく読み込まれないMOD：{ids}", "게임이 이 모드를 건너뜁니다. 설치되지 않았거나, 체크되지 않았거나, 함께 건너뛰는 모드: {ids}",
        "El juego omitirá este mod. No instalados, no marcados u omitidos también: {ids}", "Игра пропустит этот мод. Не установлены, не отмечены или тоже пропущены: {ids}", "O jogo vai ignorar este mod. Não instalados, não marcados ou também ignorados: {ids}", "Το παιχνίδι θα παραλείψει αυτό το mod. Μη εγκατεστημένα, μη επιλεγμένα ή επίσης παραλειπόμενα: {ids}",
        "Das Spiel überspringt diesen Mod. Nicht installiert, nicht angehakt oder selbst übersprungen: {ids}", "Le jeu ignorera ce mod. Non installés, non cochés ou eux aussi ignorés : {ids}", "Le jeu ignorera ce mod. Non installés, non cochés ou eux aussi ignorés : {ids}", "Gra pominie ten mod. Niezainstalowane, niezaznaczone lub też pomijane: {ids}", "Гра пропустить цей мод. Не встановлені, не позначені або теж пропущені: {ids}";
    file_in_both(name: &str): "{name} in the game differs from the one in your User Dropbox folder; rename or remove one", "游戏中的 {name} 与 User Dropbox 文件夹中的不同，请重命名或删除其中一个", "遊戲中的 {name} 與 User Dropbox 資料夾中的不同，請重新命名或刪除其中一個", "ゲーム内の {name} は User Dropbox フォルダーのものと内容が違います。どちらかの名前を変えるか削除してください", "게임의 {name}이(가) User Dropbox 폴더의 것과 다릅니다. 이름을 바꾸거나 하나를 제거하세요",
        "{name} en el juego difiere del de tu carpeta User Dropbox; renombra o quita uno", "{name} в игре отличается от файла в вашей папке User Dropbox; переименуйте или удалите один из них", "{name} no jogo é diferente do que está na sua pasta User Dropbox; renomeie ou remova um", "Το {name} στο παιχνίδι διαφέρει από αυτό στον φάκελο User Dropbox σας· μετονομάστε ή αφαιρέστε ένα",
        "{name} im Spiel weicht von der Datei in deinem User-Dropbox-Ordner ab; benenne eine um oder entferne sie", "{name} dans le jeu diffère de celui de votre dossier User Dropbox ; renommez-en un ou retirez-le", "{name} dans le jeu diffère de celui de votre dossier User Dropbox; renommez-en un ou retirez-le", "{name} w grze różni się od tego w folderze User Dropbox; zmień nazwę lub usuń jeden", "{name} у грі відрізняється від файлу у вашій теці User Dropbox; перейменуйте або приберіть один із них";
    version_hover(dir: &dyn Display, file: &str): "{dir}\nGame version read from {file}", "{dir}\n游戏版本读取自 {file}", "{dir}\n遊戲版本讀取自 {file}", "{dir}\nゲームバージョンは {file} から取得", "{dir}\n게임 버전을 {file}에서 읽음",
        "{dir}\nVersión del juego leída de {file}", "{dir}\nВерсия игры прочитана из {file}", "{dir}\nVersão do jogo lida de {file}", "{dir}\nΗ έκδοση του παιχνιδιού διαβάστηκε από το {file}",
        "{dir}\nSpielversion gelesen aus {file}", "{dir}\nVersion du jeu lue dans {file}", "{dir}\nVersion du jeu lue dans {file}", "{dir}\nWersja gry odczytana z {file}", "{dir}\nВерсію гри прочитано з {file}";
    tab_mods(on: usize, n: usize): "Mods ({on}/{n})", "模组 ({on}/{n})", "模組 ({on}/{n})", "MOD ({on}/{n})", "모드 ({on}/{n})",
        "Mods ({on}/{n})", "Моды ({on}/{n})", "Mods ({on}/{n})", "Mod ({on}/{n})",
        "Mods ({on}/{n})", "Mods ({on}/{n})", "Mods ({on}/{n})", "Mody ({on}/{n})", "Моди ({on}/{n})";
    tab_pilots(on: usize, n: usize): "Custom Pilots ({on}/{n})", "自定义驾驶员 ({on}/{n})", "自訂駕駛員 ({on}/{n})", "カスタムパイロット ({on}/{n})", "사용자 지정 파일럿 ({on}/{n})",
        "Pilotos ({on}/{n})", "Пилоты ({on}/{n})", "Pilotos ({on}/{n})", "Πιλότοι ({on}/{n})",
        "Piloten ({on}/{n})", "Pilotes ({on}/{n})", "Pilotes ({on}/{n})", "Piloci ({on}/{n})", "Пілоти ({on}/{n})";
    game_version_is(version: &str): "Game version {version}", "游戏版本 {version}", "遊戲版本 {version}", "ゲームバージョン {version}", "게임 버전 {version}",
        "Versión del juego {version}", "Версия игры {version}", "Versão do jogo {version}", "Έκδοση παιχνιδιού {version}",
        "Spielversion {version}", "Version du jeu {version}", "Version du jeu {version}", "Wersja gry {version}", "Версія гри {version}";
    manager_version(version: &str): "Mod manager {version}", "模组管理器 {version}", "模組管理器 {version}", "MODマネージャー {version}", "모드 매니저 {version}",
        "Gestor de mods {version}", "Менеджер модов {version}", "Gerenciador de mods {version}", "Διαχειριστής mod {version}",
        "Mod-Manager {version}", "Gestionnaire de mods {version}", "Gestionnaire de mods {version}", "Menedżer modów {version}", "Менеджер модів {version}";
    delete_breaks(needed: &str, stops: &str): "These mods need {needed} and will stop working:\n{stops}", "以下模组需要 {needed}，删除后将无法运行：\n{stops}", "以下模組需要 {needed}，刪除後將無法運作：\n{stops}", "次のMODは {needed} を必要とするため、動作しなくなります：\n{stops}", "다음 모드는 {needed}이(가) 필요하므로 작동하지 않게 됩니다:\n{stops}",
        "Estos mods necesitan {needed} y dejarán de funcionar:\n{stops}", "Эти моды требуют {needed} и перестанут работать:\n{stops}", "Estes mods precisam de {needed} e vão parar de funcionar:\n{stops}", "Αυτά τα mod χρειάζονται το {needed} και θα σταματήσουν να λειτουργούν:\n{stops}",
        "Diese Mods benötigen {needed} und funktionieren dann nicht mehr:\n{stops}", "Ces mods ont besoin de {needed} et ne fonctionneront plus :\n{stops}", "Ces mods ont besoin de {needed} et ne fonctionneront plus :\n{stops}", "Te mody wymagają {needed} i przestaną działać:\n{stops}", "Ці моди потребують {needed} і перестануть працювати:\n{stops}";
    delete_one(name: &str): "Delete {name}?", "删除 {name}？", "刪除 {name}？", "{name} を削除しますか？", "{name}을(를) 삭제할까요?",
        "¿Eliminar {name}?", "Удалить {name}?", "Excluir {name}?", "Διαγραφή του {name};",
        "{name} löschen?", "Supprimer {name} ?", "Supprimer {name}?", "Usunąć {name}?", "Видалити {name}?";
    packs_on(on: usize, n: usize): "{on}/{n} PACKS", "{on}/{n} 个包", "{on}/{n} 個包", "{on}/{n} パック", "팩 {on}/{n}",
        "{on}/{n} PACKS", "{on}/{n} ПАКЕТОВ", "{on}/{n} PACOTES", "{on}/{n} ΠΑΚΕΤΑ",
        "{on}/{n} PAKETE", "{on}/{n} PACKS", "{on}/{n} PACKS", "{on}/{n} PACZEK", "{on}/{n} ПАКЕТІВ";
    packs_of(name: &str): "Packs of {name}", "{name} 的包", "{name} 的包", "{name} のパック", "{name}의 팩",
        "Packs de {name}", "Пакеты {name}", "Pacotes de {name}", "Πακέτα του {name}",
        "Pakete von {name}", "Packs de {name}", "Packs de {name}", "Paczki {name}", "Пакети {name}";
    add_mods_q(n: usize, s: &str): "Add {n} mod{s} from this folder?", "从此文件夹添加 {n} 个模组？", "從此資料夾新增 {n} 個模組？", "このフォルダーから {n} 個のMODを追加しますか？", "이 폴더에서 모드 {n}개를 추가할까요?",
        "¿Añadir mods de esta carpeta ({n})?", "Добавить моды из этой папки ({n})?", "Adicionar mods desta pasta ({n})?", "Προσθήκη mod από αυτόν τον φάκελο ({n});",
        "Mods aus diesem Ordner hinzufügen ({n})?", "Ajouter des mods de ce dossier ({n}) ?", "Ajouter des mods de ce dossier ({n})?", "Dodać mody z tego folderu ({n})?", "Додати моди з цієї теки ({n})?";
    add_mods(n: usize, s: &str): "Add {n} mod{s}", "添加 {n} 个模组", "新增 {n} 個模組", "{n} 個のMODを追加", "모드 {n}개 추가",
        "Añadir mods ({n})", "Добавить моды ({n})", "Adicionar mods ({n})", "Προσθήκη mod ({n})",
        "Mods hinzufügen ({n})", "Ajouter des mods ({n})", "Ajouter des mods ({n})", "Dodaj mody ({n})", "Додати моди ({n})";
    added_mods(n: usize, s: &str): "Added {n} mod{s}.", "已添加 {n} 个模组。", "已新增 {n} 個模組。", "{n} 個のMODを追加しました。", "모드 {n}개를 추가했습니다.",
        "Mods añadidos: {n}.", "Добавлено модов: {n}.", "Mods adicionados: {n}.", "Προστέθηκαν mod: {n}.",
        "Mods hinzugefügt: {n}.", "Mods ajoutés : {n}.", "Mods ajoutés : {n}.", "Dodane mody: {n}.", "Додано модів: {n}.";
    package_counts(new: usize, installed: usize): "{new} new, {installed} already installed.", "{new} 个新模组，{installed} 个已安装。", "{new} 個新模組，{installed} 個已安裝。", "新規 {new} 件、インストール済み {installed} 件。", "새 모드 {new}개, 이미 설치됨 {installed}개.",
        "Nuevos: {new}. Ya instalados: {installed}.", "Новых: {new}. Уже установлено: {installed}.", "Novos: {new}. Já instalados: {installed}.", "Νέα: {new}. Ήδη εγκατεστημένα: {installed}.",
        "Neu: {new}. Schon installiert: {installed}.", "Nouveaux : {new}. Déjà installés : {installed}.", "Nouveaux : {new}. Déjà installés : {installed}.", "Nowe: {new}. Już zainstalowane: {installed}.", "Нових: {new}. Уже встановлено: {installed}.";
    package_unreadable(names: &str): "Could not be read: {names}", "无法读取：{names}", "無法讀取：{names}", "読み込めません：{names}", "읽을 수 없음: {names}",
        "No se pudieron leer: {names}", "Не удалось прочитать: {names}", "Não foi possível ler: {names}", "Δεν διαβάστηκαν: {names}",
        "Nicht lesbar: {names}", "Illisibles : {names}", "Illisibles : {names}", "Nie można odczytać: {names}", "Не вдалося прочитати: {names}";
    version_of(name: &str): "Version of {name}", "{name} 的版本", "{name} 的版本", "{name} のバージョン", "{name}의 버전",
        "Versión de {name}", "Версия {name}", "Versão de {name}", "Έκδοση του {name}",
        "Version von {name}", "Version de {name}", "Version de {name}", "Wersja {name}", "Версія {name}";
    delete_version(version: &str): "Delete version {version}", "删除版本 {version}", "刪除版本 {version}", "バージョン {version} を削除", "버전 {version} 삭제",
        "Eliminar la versión {version}", "Удалить версию {version}", "Excluir a versão {version}", "Διαγραφή της έκδοσης {version}",
        "Version {version} löschen", "Supprimer la version {version}", "Supprimer la version {version}", "Usuń wersję {version}", "Видалити версію {version}";
    for_game(version: &str): "game {version}", "游戏 {version}", "遊戲 {version}", "ゲーム {version}", "게임 {version}",
        "juego {version}", "игра {version}", "jogo {version}", "παιχνίδι {version}",
        "Spiel {version}", "jeu {version}", "jeu {version}", "gra {version}", "гра {version}";
    mod_versions(name: &str, n: usize): "{name} ({n} versions)", "{name}（{n} 个版本）", "{name}（{n} 個版本）", "{name}（{n} 個のバージョン）", "{name} (버전 {n}개)",
        "{name} (versiones: {n})", "{name} (версий: {n})", "{name} (versões: {n})", "{name} (εκδόσεις: {n})",
        "{name} (Versionen: {n})", "{name} (versions : {n})", "{name} (versions : {n})", "{name} (wersje: {n})", "{name} (версій: {n})";
    delete_mods_q(n: usize): "Delete {n} mods?", "删除 {n} 个模组？", "刪除 {n} 個模組？", "{n} 個のMODを削除しますか？", "모드 {n}개를 삭제할까요?",
        "¿Eliminar mods ({n})?", "Удалить моды ({n})?", "Excluir mods ({n})?", "Διαγραφή mod ({n});",
        "Mods löschen ({n})?", "Supprimer des mods ({n}) ?", "Supprimer des mods ({n})?", "Usunąć mody ({n})?", "Видалити моди ({n})?";
    delete_pilots_q(n: usize): "Delete {n} pilots?", "删除 {n} 名驾驶员？", "刪除 {n} 名駕駛員？", "{n} 人のパイロットを削除しますか？", "파일럿 {n}명을 삭제할까요?",
        "¿Eliminar pilotos ({n})?", "Удалить пилотов ({n})?", "Excluir pilotos ({n})?", "Διαγραφή πιλότων ({n});",
        "Piloten löschen ({n})?", "Supprimer des pilotes ({n}) ?", "Supprimer des pilotes ({n})?", "Usunąć pilotów ({n})?", "Видалити пілотів ({n})?";
    delete_mods_menu(n: usize): "Delete {n} mods…", "删除 {n} 个模组…", "刪除 {n} 個模組…", "{n} 個のMODを削除…", "모드 {n}개 삭제…",
        "Eliminar mods ({n})…", "Удалить моды ({n})…", "Excluir mods ({n})…", "Διαγραφή mod ({n})…",
        "Mods löschen ({n})…", "Supprimer des mods ({n})…", "Supprimer des mods ({n})…", "Usuń mody ({n})…", "Видалити моди ({n})…";
    delete_pilots_menu(n: usize): "Delete {n} pilots…", "删除 {n} 名驾驶员…", "刪除 {n} 名駕駛員…", "{n} 人のパイロットを削除…", "파일럿 {n}명 삭제…",
        "Eliminar pilotos ({n})…", "Удалить пилотов ({n})…", "Excluir pilotos ({n})…", "Διαγραφή πιλότων ({n})…",
        "Piloten löschen ({n})…", "Supprimer des pilotes ({n})…", "Supprimer des pilotes ({n})…", "Usuń pilotów ({n})…", "Видалити пілотів ({n})…";
    file_conflicts(n: usize, s: &str): "⚠ {n} file conflict{s}", "⚠ {n} 个文件冲突", "⚠ {n} 個檔案衝突", "⚠ ファイル競合 {n} 件", "⚠ 파일 충돌 {n}개",
        "⚠ Conflictos de archivos: {n}", "⚠ Конфликтов файлов: {n}", "⚠ Conflitos de arquivos: {n}", "⚠ Συγκρούσεις αρχείων: {n}",
        "⚠ Dateikonflikte: {n}", "⚠ Conflits de fichiers : {n}", "⚠ Conflits de fichiers : {n}", "⚠ Konflikty plików: {n}", "⚠ Конфліктів файлів: {n}";
    in_mods_folder(n: usize): "{n} in the game's mods folder", "游戏模组文件夹中有 {n} 个", "遊戲模組資料夾中有 {n} 個", "ゲームのMODフォルダーに {n} 件", "게임 모드 폴더에 {n}개",
        "En la carpeta de mods del juego: {n}", "В папке модов игры: {n}", "Na pasta de mods do jogo: {n}", "Στον φάκελο mod του παιχνιδιού: {n}",
        "Im Mod-Ordner des Spiels: {n}", "Dans le dossier mods du jeu : {n}", "Dans le dossier mods du jeu : {n}", "W folderze modów gry: {n}", "У теці модів гри: {n}";
    updates_waiting(n: usize): "{n} update(s) waiting", "{n} 个更新等待中", "{n} 個更新等待中", "更新待ち {n} 件", "업데이트 대기 중 {n}개",
        "Actualizaciones pendientes: {n}", "Ожидают обновления: {n}", "Atualizações pendentes: {n}", "Ενημερώσεις σε αναμονή: {n}",
        "Wartende Updates: {n}", "Mises à jour en attente : {n}", "Mises à jour en attente : {n}", "Oczekujące aktualizacje: {n}", "Оновлень у черзі: {n}";
    selected(n: usize): "{n} selected", "已选 {n} 项", "已選 {n} 項", "{n} 件選択中", "{n}개 선택됨",
        "Selección: {n}", "Выбрано: {n}", "Selecionados: {n}", "Επιλεγμένα: {n}",
        "Ausgewählt: {n}", "Sélection : {n}", "Sélection : {n}", "Zaznaczone: {n}", "Вибрано: {n}";
    mod_hover(description: &str, id: &str, version: &str, game: &str): "{description}\n\nid: {id}   version: {version}   made for game version: {game}", "{description}\n\nid：{id}   版本：{version}   适用游戏版本：{game}", "{description}\n\nid：{id}   版本：{version}   適用遊戲版本：{game}", "{description}\n\nid：{id}   バージョン：{version}   対応ゲームバージョン：{game}", "{description}\n\nid: {id}   버전: {version}   대상 게임 버전: {game}",
        "{description}\n\nid: {id}   versión: {version}   hecho para la versión del juego: {game}", "{description}\n\nid: {id}   версия: {version}   для версии игры: {game}", "{description}\n\nid: {id}   versão: {version}   feito para a versão do jogo: {game}", "{description}\n\nid: {id}   έκδοση: {version}   για έκδοση παιχνιδιού: {game}",
        "{description}\n\nid: {id}   Version: {version}   für Spielversion: {game}", "{description}\n\nid : {id}   version : {version}   prévu pour la version du jeu : {game}", "{description}\n\nid : {id}   version : {version}   prévu pour la version du jeu : {game}", "{description}\n\nid: {id}   wersja: {version}   dla wersji gry: {game}", "{description}\n\nid: {id}   версія: {version}   для версії гри: {game}";
    conflicts_warning(n: usize, s: &str): "⚠ {n} conflict{s} between ticked mods. Some of their changes will be overwritten.", "⚠ 已勾选的模组之间有 {n} 个冲突，部分更改会被覆盖。", "⚠ 已勾選的模組之間有 {n} 個衝突，部分變更會被覆寫。", "⚠ チェックしたMODの間に競合が {n} 件あります。一部の変更は上書きされます。", "⚠ 체크한 모드 사이에 충돌이 {n}개 있습니다. 일부 변경 사항이 덮어써집니다.",
        "⚠ Conflictos entre mods marcados: {n}. Algunos de sus cambios se sobrescribirán.", "⚠ Конфликтов между отмеченными модами: {n}. Часть их изменений будет перезаписана.", "⚠ Conflitos entre os mods marcados: {n}. Algumas alterações serão sobrescritas.", "⚠ Συγκρούσεις μεταξύ επιλεγμένων mod: {n}. Ορισμένες αλλαγές θα αντικατασταθούν.",
        "⚠ Konflikte zwischen angehakten Mods: {n}. Einige ihrer Änderungen werden überschrieben.", "⚠ Conflits entre mods cochés : {n}. Certaines modifications seront remplacées.", "⚠ Conflits entre mods cochés : {n}. Certaines modifications seront remplacées.", "⚠ Konflikty między zaznaczonymi modami: {n}. Część zmian zostanie nadpisana.", "⚠ Конфліктів між позначеними модами: {n}. Частину їхніх змін буде перезаписано.";
    lower_patch_wins(path: &str, keys: &str): "{path}\nMore than one mod's patch sets these. The mod lower in the game's MODS list wins:\n\n{keys}", "{path}\n多个模组的补丁设置了以下项目。以游戏 MODS 列表中靠下的模组为准：\n\n{keys}", "{path}\n多個模組的修補檔設定了以下項目。以遊戲 MODS 清單中較下方的模組為準：\n\n{keys}", "{path}\n複数のMODのパッチが次の項目を設定しています。ゲームの MODS 一覧で下にあるMODが優先されます：\n\n{keys}", "{path}\n여러 모드의 패치가 다음 항목을 설정합니다. 게임의 MODS 목록에서 아래에 있는 모드가 우선합니다:\n\n{keys}",
        "{path}\nLos parches de varios mods definen esto. Gana el mod más abajo en la lista MODS del juego:\n\n{keys}", "{path}\nЭти значения задают патчи нескольких модов. Побеждает мод ниже в списке MODS игры:\n\n{keys}", "{path}\nOs patches de mais de um mod definem estes itens. Prevalece o mod mais abaixo na lista MODS do jogo:\n\n{keys}", "{path}\nΤα ορίζουν patch περισσότερων mod. Υπερισχύει το mod πιο κάτω στη λίστα MODS του παιχνιδιού:\n\n{keys}",
        "{path}\nMehrere Mod-Patches setzen diese Werte. Der in der MODS-Liste des Spiels tiefer stehende Mod gewinnt:\n\n{keys}", "{path}\nLes patchs de plusieurs mods définissent ceci. Le mod le plus bas dans la liste MODS du jeu l'emporte :\n\n{keys}", "{path}\nLes patchs de plusieurs mods définissent ceci. Le mod le plus bas dans la liste MODS du jeu l'emporte :\n\n{keys}", "{path}\nTe wartości ustawiają łatki kilku modów. Wygrywa mod niżej na liście MODS gry:\n\n{keys}", "{path}\nЦі значення задають патчі кількох модів. Перемагає мод нижче у списку MODS гри:\n\n{keys}";
    lower_wins(path: &str): "{path}\nThe mod lower in the game's MODS list wins this file.", "{path}\n游戏 MODS 列表中靠下的模组决定此文件。", "{path}\n遊戲 MODS 清單中較下方的模組決定此檔案。", "{path}\nゲームの MODS 一覧で下にあるMODのファイルが使われます。", "{path}\n게임의 MODS 목록에서 아래에 있는 모드가 이 파일을 결정합니다.",
        "{path}\nEste archivo lo gana el mod más abajo en la lista MODS del juego.", "{path}\nЭтот файл берётся из мода, стоящего ниже в списке MODS игры.", "{path}\nO mod mais abaixo na lista MODS do jogo prevalece neste arquivo.", "{path}\nΤο αρχείο το κερδίζει το mod πιο κάτω στη λίστα MODS του παιχνιδιού.",
        "{path}\nBei dieser Datei gewinnt der in der MODS-Liste des Spiels tiefer stehende Mod.", "{path}\nLe mod le plus bas dans la liste MODS du jeu l'emporte pour ce fichier.", "{path}\nLe mod le plus bas dans la liste MODS du jeu l'emporte pour ce fichier.", "{path}\nTen plik bierze się z moda niżej na liście MODS gry.", "{path}\nЦей файл береться з мода, що нижче у списку MODS гри.";
    rename_title(name: &str): "Rename {name}", "重命名 {name}", "重新命名 {name}", "{name} の名前を変更", "{name} 이름 바꾸기",
        "Renombrar {name}", "Переименовать {name}", "Renomear {name}", "Μετονομασία του {name}",
        "{name} umbenennen", "Renommer {name}", "Renommer {name}", "Zmień nazwę: {name}", "Перейменувати {name}";
    delete_profile_q(name: &str): "Delete the profile {name}?", "删除配置档 {name}？", "刪除設定檔 {name}？", "プロファイル {name} を削除しますか？", "프로필 {name}을(를) 삭제할까요?",
        "¿Eliminar el perfil {name}?", "Удалить профиль {name}?", "Excluir o perfil {name}?", "Διαγραφή του προφίλ {name};",
        "Profil {name} löschen?", "Supprimer le profil {name} ?", "Supprimer le profil {name}?", "Usunąć profil {name}?", "Видалити профіль {name}?";
    cant_show_model(why: &str): "Can't show this model: {why}", "无法显示此模型：{why}", "無法顯示此模型：{why}", "このモデルを表示できません：{why}", "이 모델을 표시할 수 없습니다: {why}",
        "No se puede mostrar este modelo: {why}", "Не удаётся показать эту модель: {why}", "Não foi possível mostrar este modelo: {why}", "Δεν εμφανίζεται αυτό το μοντέλο: {why}",
        "Dieses Modell kann nicht angezeigt werden: {why}", "Impossible d'afficher ce modèle : {why}", "Impossible d'afficher ce modèle : {why}", "Nie można pokazać tego modelu: {why}", "Не вдається показати цю модель: {why}";
    limit_rate(min: f64, max: f64, all: f64): "The game's limit: the range is {min} to {max}, and pellets times rate can't pass {all}.", "游戏限制：范围为 {min} 到 {max}，且弹丸数 × 射速不能超过 {all}。", "遊戲限制：範圍為 {min} 到 {max}，且彈丸數 × 射速不能超過 {all}。", "ゲームの制限：範囲は {min}～{max} で、ペレット数×発射速度は {all} を超えられません。", "게임 제한: 범위는 {min}에서 {max}까지이며, 탄환 수 × 발사 속도는 {all}을(를) 넘을 수 없습니다.",
        "Límite del juego: el rango es de {min} a {max}, y perdigones por cadencia no puede superar {all}.", "Ограничение игры: диапазон от {min} до {max}, а дробины × скорострельность не могут превышать {all}.", "Limite do jogo: o intervalo é de {min} a {max}, e projéteis vezes cadência não pode passar de {all}.", "Όριο του παιχνιδιού: το εύρος είναι {min} έως {max}, και σκάγια × ρυθμός δεν ξεπερνά το {all}.",
        "Grenze des Spiels: Bereich {min} bis {max}, und Schrotkugeln mal Rate darf {all} nicht überschreiten.", "Limite du jeu : de {min} à {max}, et plombs × cadence ne peut dépasser {all}.", "Limite du jeu : de {min} à {max}, et plombs × cadence ne peut dépasser {all}.", "Limit gry: zakres od {min} do {max}, a śruciny × szybkostrzelność nie mogą przekroczyć {all}.", "Обмеження гри: діапазон від {min} до {max}, а дробини × скорострільність не більше {all}.";
    limit_rpm(min: f64, max: f64, all: f64): "The game's limit: the range is {min} to {max}, and pellets times rate can't pass {all}.", "游戏限制：范围为 {min} 到 {max}，且弹丸数 × 射速不能超过 {all}。", "遊戲限制：範圍為 {min} 到 {max}，且彈丸數 × 射速不能超過 {all}。", "ゲームの制限：範囲は {min}～{max} で、ペレット数×発射速度は {all} を超えられません。", "게임 제한: 범위는 {min}에서 {max}까지이며, 탄환 수 × 발사 속도는 {all}을(를) 넘을 수 없습니다.",
        "Límite del juego: el rango es de {min} a {max}, y perdigones por cadencia no puede superar {all}.", "Ограничение игры: диапазон от {min} до {max}, а дробины × скорострельность не могут превышать {all}.", "Limite do jogo: o intervalo é de {min} a {max}, e projéteis vezes cadência não pode passar de {all}.", "Όριο του παιχνιδιού: το εύρος είναι {min} έως {max}, και σκάγια × ρυθμός δεν ξεπερνά το {all}.",
        "Grenze des Spiels: Bereich {min} bis {max}, und Schrotkugeln mal Rate darf {all} nicht überschreiten.", "Limite du jeu : de {min} à {max}, et plombs × cadence ne peut dépasser {all}.", "Limite du jeu : de {min} à {max}, et plombs × cadence ne peut dépasser {all}.", "Limit gry: zakres od {min} do {max}, a śruciny × szybkostrzelność nie mogą przekroczyć {all}.", "Обмеження гри: діапазон від {min} до {max}, а дробини × скорострільність не більше {all}.";
    plates_range(min: i64, max: i64): "Charges, {min} to {max}. Only for the plates style.", "可用次数，{min} 到 {max}。仅用于反应装甲类型。", "可用次數，{min} 到 {max}。僅用於反應裝甲類型。", "使用回数（{min}～{max}）。リアクティブ装甲タイプのみ。", "충전 횟수, {min}에서 {max}까지. 반응 장갑 유형에만 해당합니다.",
        "Cargas, de {min} a {max}. Solo para el estilo plates.", "Заряды, от {min} до {max}. Только для реактивной брони.", "Cargas, de {min} a {max}. Somente para o estilo plates.", "Γομώσεις, από {min} έως {max}. Μόνο για τον τύπο plates.",
        "Ladungen, {min} bis {max}. Nur für den Typ plates.", "Charges, de {min} à {max}. Uniquement pour le style plates.", "Charges, de {min} à {max}. Uniquement pour le style plates.", "Ładunki, od {min} do {max}. Tylko dla stylu plates.", "Заряди, від {min} до {max}. Лише для реактивної броні.";
    no_kit(path: &dyn Display): "Couldn't read the modding kit's limits from {path}. Nothing here is checked, so a value may be outside the game's range.", "无法从 {path} 读取模组工具包的限制。此处的数值未经检查，可能超出游戏允许的范围。", "無法從 {path} 讀取模組工具包的限制。此處的數值未經檢查，可能超出遊戲允許的範圍。", "{path} からモッディングキットの制限を読み込めませんでした。値は確認されないため、ゲームの範囲外になる可能性があります。", "{path}에서 모딩 키트의 제한을 읽을 수 없습니다. 여기서는 아무것도 검사하지 않으므로 값이 게임 범위를 벗어날 수 있습니다.",
        "No se pudieron leer los límites del kit de modding en {path}. Aquí no se comprueba nada, así que un valor puede quedar fuera del rango del juego.", "Не удалось прочитать ограничения набора для моддинга из {path}. Здесь ничего не проверяется, поэтому значение может выйти за пределы игры.", "Não foi possível ler os limites do kit de modding em {path}. Nada aqui é verificado, então um valor pode ficar fora do intervalo do jogo.", "Δεν διαβάστηκαν τα όρια του κιτ modding από το {path}. Τίποτα εδώ δεν ελέγχεται, οπότε μια τιμή μπορεί να βγει εκτός εύρους.",
        "Die Grenzwerte des Modding-Kits ließen sich nicht aus {path} lesen. Hier wird nichts geprüft, ein Wert kann außerhalb des Spielbereichs liegen.", "Impossible de lire les limites du kit de modding depuis {path}. Rien n'est vérifié ici : une valeur peut sortir de la plage du jeu.", "Impossible de lire les limites du kit de modding depuis {path}. Rien n'est vérifié ici : une valeur peut sortir de la plage du jeu.", "Nie udało się odczytać limitów zestawu moddingowego z {path}. Nic tu nie jest sprawdzane, więc wartość może wyjść poza zakres gry.", "Не вдалося прочитати обмеження набору для модингу з {path}. Тут нічого не перевіряється, тож значення може вийти за межі гри.";
    stat_help(help: &str, min: f64, max: f64, default: f64): "{help}\n{min} to {max}. The game's own: {default}.", "{help}\n范围 {min} 到 {max}。游戏默认：{default}。", "{help}\n範圍 {min} 到 {max}。遊戲預設：{default}。", "{help}\n範囲 {min}～{max}。ゲーム標準：{default}。", "{help}\n{min}에서 {max}까지. 게임 기본값: {default}.",
        "{help}\nDe {min} a {max}. Valor del juego: {default}.", "{help}\nОт {min} до {max}. В игре: {default}.", "{help}\nDe {min} a {max}. Valor do jogo: {default}.", "{help}\n{min} έως {max}. Του παιχνιδιού: {default}.",
        "{help}\n{min} bis {max}. Im Spiel: {default}.", "{help}\nDe {min} à {max}. Valeur du jeu : {default}.", "{help}\nDe {min} à {max}. Valeur du jeu : {default}.", "{help}\nOd {min} do {max}. W grze: {default}.", "{help}\nВід {min} до {max}. У грі: {default}.";
    strain_follows(leader: &str): "Follows {leader} until you set it", "设置前跟随{leader}", "設定前跟隨{leader}", "設定するまで{leader}に従います", "설정하기 전까지 {leader}을(를) 따릅니다",
        "Sigue a {leader} hasta que lo definas", "Следует за {leader}, пока не зададите", "Segue {leader} até você definir", "Ακολουθεί το {leader} ώσπου να το ορίσετε",
        "Folgt {leader}, bis du es setzt", "Suit {leader} tant que vous ne le définissez pas", "Suit {leader} tant que vous ne le définissez pas", "Podąża za {leader}, dopóki nie ustawisz", "Слідує за {leader}, доки не задасте";
    game_value(value: &str): "game: {value}", "游戏：{value}", "遊戲：{value}", "ゲーム：{value}", "게임: {value}",
        "juego: {value}", "игра: {value}", "jogo: {value}", "παιχνίδι: {value}",
        "Spiel: {value}", "jeu : {value}", "jeu : {value}", "gra: {value}", "гра: {value}";
    mod_id(id: &str): "Id: {id}", "ID：{id}", "ID：{id}", "ID：{id}", "ID: {id}",
        "Id: {id}", "Id: {id}", "Id: {id}", "Id: {id}",
        "ID: {id}", "Id : {id}", "Id : {id}", "Id: {id}", "Id: {id}";
    id_reserved(id: &str): "The game keeps the name \"{id}\" for itself.", "名称“{id}”由游戏保留。", "名稱「{id}」由遊戲保留。", "「{id}」という名前はゲームが使っています。", "\"{id}\" 이름은 게임이 사용합니다.",
        "El juego se reserva el nombre \"{id}\".", "Игра оставляет имя \"{id}\" за собой.", "O jogo reserva o nome \"{id}\" para si.", "Το παιχνίδι κρατά το όνομα \"{id}\" για τον εαυτό του.",
        "Das Spiel behält den Namen \"{id}\" für sich.", "Le jeu se réserve le nom \"{id}\".", "Le jeu se réserve le nom \"{id}\".", "Gra zastrzega nazwę \"{id}\" dla siebie.", "Гра залишає назву \"{id}\" за собою.";
    no_game_files(path: &dyn Display): "Found no game guns or shields in {path}.", "在 {path} 中未找到游戏的枪械或盾牌。", "在 {path} 中找不到遊戲的槍械或盾牌。", "{path} にゲームの銃やシールドがありません。", "{path}에서 게임의 총기나 방패를 찾지 못했습니다.",
        "No se encontraron armas ni escudos del juego en {path}.", "В {path} не найдено игровое оружие или щиты.", "Nenhuma arma ou escudo do jogo encontrado em {path}.", "Δεν βρέθηκαν όπλα ή ασπίδες του παιχνιδιού στο {path}.",
        "Keine Spielwaffen oder -schilde in {path} gefunden.", "Aucune arme ni aucun bouclier du jeu dans {path}.", "Aucune arme ni aucun bouclier du jeu dans {path}.", "Nie znaleziono broni ani tarcz z gry w {path}.", "У {path} не знайдено ігрової зброї чи щитів.";
    uses(value: &str): "uses {value}", "实际 {value}", "實際 {value}", "実際 {value}", "실제 {value}",
        "usa {value}", "фактически {value}", "usa {value}", "χρησιμοποιεί {value}",
        "nutzt {value}", "réel : {value}", "réel : {value}", "używa {value}", "фактично {value}";
    old_game(version: &str, since: &str): "The game is {version}. Pellets, round speed, reload, sounds, scope and the handling numbers need {since} or newer.", "当前游戏为 {version}。弹丸数、弹速、装填、音效、瞄准镜和操控数值需要 {since} 或更新版本。", "目前遊戲為 {version}。彈丸數、彈速、裝填、音效、瞄準鏡和操控數值需要 {since} 或更新版本。", "ゲームは {version} です。ペレット数、弾速、リロード、サウンド、スコープ、操作性の値には {since} 以降が必要です。", "게임은 {version}입니다. 탄환 수, 탄속, 재장전, 사운드, 조준경 및 조작성 수치에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Perdigones, velocidad del proyectil, recarga, sonidos, mira y valores de manejo necesitan {since} o posterior.", "Версия игры — {version}. Дробины, скорость снаряда, перезарядка, звуки, прицел и параметры управляемости требуют {since} или новее.", "O jogo é {version}. Projéteis, velocidade do projétil, recarga, sons, luneta e valores de manuseio exigem {since} ou mais recente.", "Το παιχνίδι είναι {version}. Σκάγια, ταχύτητα βλήματος, επαναγέμιση, ήχοι, διόπτρα και τιμές χειρισμού χρειάζονται {since} ή νεότερη.",
        "Das Spiel ist {version}. Schrotkugeln, Geschossgeschwindigkeit, Nachladen, Sounds, Zielfernrohr und Handhabungswerte benötigen {since} oder neuer.", "Le jeu est en {version}. Plombs, vitesse du projectile, rechargement, sons, lunette et maniabilité nécessitent {since} ou plus récent.", "Le jeu est en {version}. Plombs, vitesse du projectile, rechargement, sons, lunette et maniabilité nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Śruciny, prędkość pocisku, przeładowanie, dźwięki, celownik i obsługa wymagają {since} lub nowszej.", "Версія гри {version}. Дробини, швидкість снаряда, перезаряджання, звуки, приціл і параметри керованості потребують {since} або новішої.";
    pylon_old_game(version: &str, since: &str): "The game is {version}. It offers a gun on a back pylon from {since}.", "当前游戏为 {version}。从 {since} 起才能在背部挂架上装备枪械。", "目前遊戲為 {version}。從 {since} 起才能在背部掛架上裝備槍械。", "ゲームは {version} です。背部パイロンへの銃の装備は {since} 以降です。", "게임은 {version}입니다. 후방 파일런에 총을 장착하는 기능은 {since}부터입니다.",
        "El juego es {version}. Ofrece armas en un pilón trasero desde la {since}.", "Версия игры {version}. Оружие на заднем пилоне она предлагает с {since}.", "O jogo é {version}. Ele oferece arma em pilone traseiro a partir da {since}.", "Το παιχνίδι είναι {version}. Προσφέρει όπλο σε πίσω πυλώνα από την {since}.",
        "Das Spiel ist {version}. Waffen auf Rückenpylonen bietet es ab {since} an.", "Le jeu est en {version}. Il propose une arme sur pylône arrière à partir de {since}.", "Le jeu est en {version}. Il propose une arme sur pylône arrière à partir de {since}.", "Gra ma wersję {version}. Broń na tylnym pylonie proponuje od {since}.", "Версія гри {version}. Зброю на задньому пілоні вона пропонує з {since}.";
    patch_note(target: &str): "A patch: it changes only the keys it names in {target}. The editor has no form for it yet.", "这是补丁：它只更改 {target} 中它列出的键。编辑器暂时没有它的编辑表单。", "這是修補檔：它只變更 {target} 中它列出的鍵。編輯器暫時沒有它的編輯表單。", "これはパッチです。{target} のうち、指定したキーだけを変更します。エディターに編集フォームはまだありません。", "패치입니다. {target}에서 지정한 키만 변경합니다. 편집기에는 아직 편집 양식이 없습니다.",
        "Un parche: solo cambia las claves que nombra en {target}. El editor aún no tiene formulario para él.", "Это патч: меняет только названные в нём ключи в {target}. Формы для него в редакторе пока нет.", "Um patch: muda apenas as chaves que nomeia em {target}. O editor ainda não tem formulário para ele.", "Ένα patch: αλλάζει μόνο τα κλειδιά που ονομάζει στο {target}. Ο επεξεργαστής δεν έχει ακόμη φόρμα για αυτό.",
        "Ein Patch: ändert nur die darin genannten Schlüssel in {target}. Der Editor hat noch kein Formular dafür.", "Un patch : il ne change que les clés qu'il nomme dans {target}. L'éditeur n'a pas encore de formulaire.", "Un patch : il ne change que les clés qu'il nomme dans {target}. L'éditeur n'a pas encore de formulaire.", "Łatka: zmienia tylko klucze wymienione w {target}. Edytor nie ma jeszcze dla niej formularza.", "Це патч: змінює лише названі в ньому ключі в {target}. Форми для нього в редакторі поки немає.";
    old_projectile(version: &str, since: &str): "The game is {version}. Projectile settings need {since} or newer.", "当前游戏为 {version}。弹体设置需要 {since} 或更新版本。", "目前遊戲為 {version}。彈體設定需要 {since} 或更新版本。", "ゲームは {version} です。弾体の設定には {since} 以降が必要です。", "게임은 {version}입니다. 발사체 설정에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Los ajustes de proyectil necesitan {since} o superior.", "Версия игры {version}. Настройкам снаряда нужна {since} или новее.", "O jogo é {version}. As configurações de projétil precisam de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Οι ρυθμίσεις βλήματος χρειάζονται {since} ή νεότερο.",
        "Das Spiel ist {version}. Projektileinstellungen brauchen {since} oder neuer.", "Le jeu est en {version}. Les réglages de projectile nécessitent {since} ou plus récent.", "Le jeu est en {version}. Les réglages de projectile nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Ustawienia pocisku wymagają {since} lub nowszej.", "Версія гри {version}. Налаштуванням снаряда потрібна {since} або новіша.";
    old_hangar(version: &str, since: &str): "The game is {version}. The hangar tab, research locks and drag need {since} or newer.", "当前游戏为 {version}。机库分类、研发解锁和阻力需要 {since} 或更新版本。", "目前遊戲為 {version}。機庫分類、研發解鎖和阻力需要 {since} 或更新版本。", "ゲームは {version} です。格納庫のタブ、研究による解禁、空気抵抗には {since} 以降が必要です。", "게임은 {version}입니다. 격납고 탭, 연구 해금, 공기 저항에는 {since} 이상이 필요합니다.",
        "El juego es {version}. La pestaña del hangar, los bloqueos por investigación y la resistencia necesitan {since} o superior.", "Версия игры {version}. Вкладке ангара, блокировкам исследований и сопротивлению нужна {since} или новее.", "O jogo é {version}. A aba do hangar, as travas de pesquisa e o arrasto precisam de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Η καρτέλα υποστέγου, τα κλειδώματα έρευνας και η οπισθέλκουσα χρειάζονται {since} ή νεότερο.",
        "Das Spiel ist {version}. Hangar-Tab, Forschungssperren und Luftwiderstand brauchen {since} oder neuer.", "Le jeu est en {version}. L'onglet du hangar, les verrous de recherche et la traînée nécessitent {since} ou plus récent.", "Le jeu est en {version}. L'onglet du hangar, les verrous de recherche et la traînée nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Karta hangaru, blokady badań i opór wymagają {since} lub nowszej.", "Версія гри {version}. Вкладці ангара, блокуванням досліджень та опору потрібна {since} або новіша.";
    research_missing(id: &str): "No installed mod has research named {id}, so this item stays locked.", "已安装的模组中没有名为 {id} 的研发项目，因此此装备会一直处于锁定状态。", "已安裝的模組中沒有名為 {id} 的研發項目，因此此裝備會一直處於鎖定狀態。", "インストール済みのMODに {id} という研究がないため、この装備は解禁されません。", "설치된 모드에 {id}라는 연구가 없으므로 이 장비는 계속 잠겨 있습니다.",
        "Ningún mod instalado tiene una investigación llamada {id}, así que este objeto sigue bloqueado.", "Ни в одном установленном моде нет исследования {id}, поэтому предмет остаётся заблокированным.", "Nenhum mod instalado tem pesquisa chamada {id}, então este item continua bloqueado.", "Κανένα εγκατεστημένο mod δεν έχει έρευνα με όνομα {id}, οπότε το αντικείμενο μένει κλειδωμένο.",
        "Kein installierter Mod hat eine Forschung namens {id}, daher bleibt der Gegenstand gesperrt.", "Aucun mod installé n'a de recherche nommée {id}, cet objet reste donc verrouillé.", "Aucun mod installé n'a de recherche nommée {id}, cet objet reste donc verrouillé.", "Żaden zainstalowany mod nie ma badania o nazwie {id}, więc przedmiot pozostaje zablokowany.", "Жоден встановлений мод не має дослідження {id}, тому предмет лишається заблокованим.";
    unnamed_machine(id: &str): "TSF {id}", "战术机 {id}", "戰術機 {id}", "戦術機 {id}", "전술기 {id}",
        "TSF {id}", "TSF {id}", "TSF {id}", "TSF {id}",
        "TSF {id}", "TSF {id}", "TSF {id}", "TSF {id}", "TSF {id}";
    grade_row(grades: &str): "Grade {grades}", "评级 {grades}", "評級 {grades}", "評価 {grades}", "등급 {grades}",
        "Nota {grades}", "Оценка {grades}", "Nota {grades}", "Βαθμός {grades}",
        "Note {grades}", "Note {grades}", "Note {grades}", "Ocena {grades}", "Оцінка {grades}";
    locked_by(name: &str, node: &str): "{name} (locked by {node})", "{name}（已由 {node} 锁定）", "{name}（已由 {node} 鎖定）", "{name}（{node} で解禁）", "{name} ({node}에서 해금)",
        "{name} (bloqueado por {node})", "{name} (заблокировано: {node})", "{name} (bloqueado por {node})", "{name} (κλειδωμένο από {node})",
        "{name} (gesperrt durch {node})", "{name} (verrouillé par {node})", "{name} (verrouillé par {node})", "{name} (zablokowane przez {node})", "{name} (заблоковано: {node})";
    from_mod(name: &str, mod_name: &str): "{name} ({mod_name})", "{name}（{mod_name}）", "{name}（{mod_name}）", "{name}（{mod_name}）", "{name} ({mod_name})",
        "{name} ({mod_name})", "{name} ({mod_name})", "{name} ({mod_name})", "{name} ({mod_name})",
        "{name} ({mod_name})", "{name} ({mod_name})", "{name} ({mod_name})", "{name} ({mod_name})", "{name} ({mod_name})";
    points_from(points: &str, mod_name: &str): "{points} comes from {mod_name}. Players need that mod too.", "{points} 来自 {mod_name}。玩家也需要该模组。", "{points} 來自 {mod_name}。玩家也需要該模組。", "{points} は {mod_name} のものです。プレイヤーにはそのMODも必要です。", "{points}은(는) {mod_name}의 것입니다. 플레이어에게 그 모드도 필요합니다.",
        "{points} viene de {mod_name}. Los jugadores también necesitan ese mod.", "{points} берётся из {mod_name}. Игрокам нужен и этот мод.", "{points} vem de {mod_name}. Os jogadores também precisam desse mod.", "Το {points} προέρχεται από το {mod_name}. Οι παίκτες χρειάζονται κι εκείνο το mod.",
        "{points} stammt aus {mod_name}. Spieler brauchen auch diesen Mod.", "{points} vient de {mod_name}. Les joueurs ont aussi besoin de ce mod.", "{points} vient de {mod_name}. Les joueurs ont aussi besoin de ce mod.", "{points} pochodzi z {mod_name}. Gracze potrzebują też tego moda.", "{points} походить з {mod_name}. Гравцям потрібен і цей мод.";
    points_unknown(points: &str, node: &str): "No mod defines the points {points}, so {node} can't be researched.", "没有模组定义点数 {points}，因此无法研发 {node}。", "沒有模組定義點數 {points}，因此無法研發 {node}。", "ポイント {points} を定義するMODがないため、{node} は研究できません。", "포인트 {points}을(를) 정의한 모드가 없어 {node}은(는) 연구할 수 없습니다.",
        "Ningún mod define los puntos {points}, así que {node} no se puede investigar.", "Ни один мод не задаёт очки {points}, поэтому {node} нельзя исследовать.", "Nenhum mod define os pontos {points}, então {node} não pode ser pesquisado.", "Κανένα mod δεν ορίζει τους πόντους {points}, οπότε το {node} δεν μπορεί να ερευνηθεί.",
        "Kein Mod definiert die Punkte {points}, daher kann {node} nicht erforscht werden.", "Aucun mod ne définit les points {points}, {node} ne peut donc pas être recherché.", "Aucun mod ne définit les points {points}, {node} ne peut donc pas être recherché.", "Żaden mod nie definiuje punktów {points}, więc {node} nie można zbadać.", "Жоден мод не визначає очки {points}, тому {node} не можна дослідити.";
    node_missing(node: &str, wanted: &str): "{node} needs {wanted}, and no node has that name.", "{node} 需要 {wanted}，但没有该节点。", "{node} 需要 {wanted}，但沒有該節點。", "{node} には {wanted} が必要ですが、そのノードはありません。", "{node}에는 {wanted}이(가) 필요하지만 그런 노드가 없습니다.",
        "{node} necesita {wanted}, y ningún nodo tiene ese nombre.", "{node} требует {wanted}, а узла с таким именем нет.", "{node} precisa de {wanted}, e nenhum nó tem esse nome.", "Το {node} χρειάζεται το {wanted}, και κανένας κόμβος δεν έχει αυτό το όνομα.",
        "{node} benötigt {wanted}, und kein Knoten heißt so.", "{node} nécessite {wanted}, et aucun nœud ne porte ce nom.", "{node} nécessite {wanted}, et aucun nœud ne porte ce nom.", "{node} wymaga {wanted}, a żaden węzeł nie ma takiej nazwy.", "{node} потребує {wanted}, а вузла з такою назвою немає.";
    node_needs_itself(node: &str): "{node} needs itself, so it can't be researched.", "{node} 以自身为前置，因此无法研发。", "{node} 以自身為前置，因此無法研發。", "{node} は自分自身が前提のため、研究できません。", "{node}은(는) 자기 자신이 선행이라 연구할 수 없습니다.",
        "{node} se necesita a sí mismo, así que no se puede investigar.", "{node} требует сам себя, поэтому его нельзя исследовать.", "{node} precisa de si mesmo, então não pode ser pesquisado.", "Το {node} χρειάζεται τον εαυτό του, οπότε δεν μπορεί να ερευνηθεί.",
        "{node} benötigt sich selbst und kann daher nicht erforscht werden.", "{node} a besoin de lui-même, il ne peut donc pas être recherché.", "{node} a besoin de lui-même, il ne peut donc pas être recherché.", "{node} wymaga samego siebie, więc nie można go zbadać.", "{node} потребує самого себе, тому його не можна дослідити.";
    nodes_loop(names: &str): "{names} need each other, so none of them can be researched.", "{names} 互为前置，因此都无法研发。", "{names} 互為前置，因此都無法研發。", "{names} は互いが前提のため、どれも研究できません。", "{names}은(는) 서로가 선행이라 모두 연구할 수 없습니다.",
        "{names} se necesitan entre sí, así que ninguno se puede investigar.", "{names} требуют друг друга, поэтому ни один нельзя исследовать.", "{names} precisam um do outro, então nenhum pode ser pesquisado.", "Τα {names} χρειάζονται το ένα το άλλο, οπότε κανένα δεν μπορεί να ερευνηθεί.",
        "{names} benötigen einander, daher kann keiner erforscht werden.", "{names} ont besoin les uns des autres, aucun ne peut donc être recherché.", "{names} ont besoin les uns des autres, aucun ne peut donc être recherché.", "{names} wymagają się nawzajem, więc żadnego nie można zbadać.", "{names} потребують одне одного, тому жодне не можна дослідити.";
    old_research(version: &str, since: &str): "The game is {version}. These settings need {since} or newer.", "当前游戏为 {version}。这些设置需要 {since} 或更新版本。", "目前遊戲為 {version}。這些設定需要 {since} 或更新版本。", "ゲームは {version} です。これらの設定には {since} 以降が必要です。", "게임은 {version}입니다. 이 설정에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Estos ajustes necesitan {since} o superior.", "Версия игры {version}. Этим настройкам нужна {since} или новее.", "O jogo é {version}. Estas configurações precisam de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Αυτές οι ρυθμίσεις χρειάζονται {since} ή νεότερο.",
        "Das Spiel ist {version}. Diese Einstellungen brauchen {since} oder neuer.", "Le jeu est en {version}. Ces réglages nécessitent {since} ou plus récent.", "Le jeu est en {version}. Ces réglages nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Te ustawienia wymagają {since} lub nowszej.", "Версія гри {version}. Цим налаштуванням потрібна {since} або новіша.";
    save_item_first(name: &str): "Save or discard your changes to {name} first.", "请先保存或放弃对 {name} 的更改。", "請先儲存或放棄對 {name} 的變更。", "先に {name} の変更を保存するか破棄してください。", "먼저 {name}의 변경 사항을 저장하거나 버리세요.",
        "Guarda o descarta primero tus cambios en {name}.", "Сначала сохраните или отмените изменения в {name}.", "Salve ou descarte primeiro suas alterações em {name}.", "Αποθηκεύστε ή απορρίψτε πρώτα τις αλλαγές σας στο {name}.",
        "Speichere oder verwirf zuerst deine Änderungen an {name}.", "Enregistrez ou annulez d'abord vos changements dans {name}.", "Enregistrez ou annulez d'abord vos changements dans {name}.", "Najpierw zapisz lub odrzuć zmiany w {name}.", "Спершу збережіть або відкиньте зміни в {name}.";
    old_racks(version: &str, since: &str): "The game is {version}. Racks need {since} or newer.", "当前游戏为 {version}。挂架需要 {since} 或更新版本。", "目前遊戲為 {version}。掛架需要 {since} 或更新版本。", "ゲームは {version} です。ラックには {since} 以降が必要です。", "게임은 {version}입니다. 랙에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Los contenedores necesitan {since} o superior.", "Версия игры {version}. Пусковым нужна {since} или новее.", "O jogo é {version}. Os lançadores precisam de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Οι βάσεις χρειάζονται {since} ή νεότερο.",
        "Das Spiel ist {version}. Gestelle brauchen {since} oder neuer.", "Le jeu est en {version}. Les racks nécessitent {since} ou plus récent.", "Le jeu est en {version}. Les racks nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Zasobniki wymagają {since} lub nowszej.", "Версія гри {version}. Пусковим потрібна {since} або новіша.";
    rack_cannot_fire(kind: &str): "A rack can't fire {kind}. The game skips this rack. Pick Missile or Explosive.", "挂架无法发射 {kind}。游戏会跳过此挂架。请选择导弹或爆炸弹。", "掛架無法發射 {kind}。遊戲會略過此掛架。請選擇飛彈或爆炸彈。", "ラックは {kind} を撃てません。ゲームはこのラックを読み飛ばします。ミサイルか炸裂弾を選んでください。", "랙은 {kind}을(를) 발사할 수 없습니다. 게임이 이 랙을 건너뜁니다. 미사일이나 폭발탄을 고르세요.",
        "Un contenedor no puede disparar {kind}. El juego omite este contenedor. Elige Misil o Explosivo.", "Пусковая не может стрелять {kind}. Игра пропускает эту пусковую. Выберите «Ракета» или «Фугас».", "Um lançador não pode disparar {kind}. O jogo ignora este lançador. Escolha Míssil ou Explosivo.", "Μια βάση δεν μπορεί να ρίξει {kind}. Το παιχνίδι παραλείπει αυτή τη βάση. Διαλέξτε Πύραυλος ή Εκρηκτικό.",
        "Ein Gestell kann kein {kind} verschießen. Das Spiel überspringt es. Wähle Rakete oder Sprenggeschoss.", "Un rack ne peut pas tirer {kind}. Le jeu ignore ce rack. Choisissez Missile ou Explosif.", "Un rack ne peut pas tirer {kind}. Le jeu ignore ce rack. Choisissez Missile ou Explosif.", "Zasobnik nie może strzelać rodzajem {kind}. Gra go pomija. Wybierz Rakietę lub Wybuchowy.", "Пускова не може стріляти {kind}. Гра пропускає цю пускову. Виберіть «Ракета» або «Фугас».";
    unknown_projectile_kind(kind: &str): "The file's kind, {kind}, is not one the manager knows. It is kept until you pick one.", "文件中的类型 {kind} 无法识别。在您选择类型之前会保持原样。", "檔案中的類型 {kind} 無法辨識。在您選擇類型之前會保持原樣。", "ファイルの種類 {kind} は未対応です。種類を選ぶまでそのまま保持します。", "파일의 종류 {kind}은(는) 매니저가 모르는 값입니다. 종류를 고를 때까지 그대로 둡니다.",
        "El tipo del archivo, {kind}, no es uno que conozca el gestor. Se conserva hasta que elijas uno.", "Тип в файле, {kind}, менеджеру неизвестен. Он сохраняется, пока вы не выберете другой.", "O tipo do arquivo, {kind}, não é conhecido pelo gerenciador. Ele é mantido até você escolher um.", "Το είδος του αρχείου, {kind}, δεν είναι γνωστό στον διαχειριστή. Διατηρείται ώσπου να διαλέξετε ένα.",
        "Die Art {kind} der Datei kennt der Manager nicht. Sie bleibt, bis du eine wählst.", "Le type du fichier, {kind}, est inconnu du gestionnaire. Il est conservé tant que vous n'en choisissez pas un.", "Le type du fichier, {kind}, est inconnu du gestionnaire. Il est conservé tant que vous n'en choisissez pas un.", "Menedżer nie zna rodzaju {kind} z pliku. Zostaje, dopóki nie wybierzesz innego.", "Тип у файлі, {kind}, менеджеру невідомий. Він зберігається, доки ви не виберете інший.";
    old_pilot_style(version: &str, since: &str): "The game is {version}. Fighting style needs {since} or newer.", "当前游戏为 {version}。战斗风格需要 {since} 或更新版本。", "目前遊戲為 {version}。戰鬥風格需要 {since} 或更新版本。", "ゲームは {version} です。戦闘スタイルには {since} 以降が必要です。", "게임은 {version}입니다. 전투 스타일에는 {since} 이상이 필요합니다.",
        "El juego es {version}. El estilo de combate necesita {since} o superior.", "Версия игры {version}. Стилю боя нужна {since} или новее.", "O jogo é {version}. O estilo de luta precisa de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Το στιλ μάχης χρειάζεται {since} ή νεότερο.",
        "Das Spiel ist {version}. Der Kampfstil braucht {since} oder neuer.", "Le jeu est en {version}. Le style de combat nécessite {since} ou plus récent.", "Le jeu est en {version}. Le style de combat nécessite {since} ou plus récent.", "Gra ma wersję {version}. Styl walki wymaga {since} lub nowszej.", "Версія гри {version}. Стилю бою потрібна {since} або новіша.";
    old_lock_on(version: &str, since: &str): "The game is {version}. Lock-on settings need {since} or newer.", "当前游戏为 {version}。锁定设置需要 {since} 或更新版本。", "目前遊戲為 {version}。鎖定設定需要 {since} 或更新版本。", "ゲームは {version} です。ロックオンの設定には {since} 以降が必要です。", "게임은 {version}입니다. 록온 설정에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Los ajustes de fijado de blanco necesitan {since} o superior.", "Версия игры {version}. Настройкам захвата цели нужна {since} или новее.", "O jogo é {version}. As configurações de trava de mira precisam de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Οι ρυθμίσεις κλειδώματος χρειάζονται {since} ή νεότερο.",
        "Das Spiel ist {version}. Zielerfassungs-Einstellungen brauchen {since} oder neuer.", "Le jeu est en {version}. Les réglages de verrouillage nécessitent {since} ou plus récent.", "Le jeu est en {version}. Les réglages de verrouillage nécessitent {since} ou plus récent.", "Gra ma wersję {version}. Ustawienia namierzania wymagają {since} lub nowszej.", "Версія гри {version}. Налаштуванням захоплення цілі потрібна {since} або новіша.";
    unknown_target_class(name: &str): "{name} (unknown)", "{name}（未知）", "{name}（未知）", "{name}（不明）", "{name} (알 수 없음)",
        "{name} (desconocido)", "{name} (неизвестно)", "{name} (desconhecido)", "{name} (άγνωστο)",
        "{name} (unbekannt)", "{name} (inconnu)", "{name} (inconnu)", "{name} (nieznany)", "{name} (невідомо)";
    old_game_files(version: &str, since: &str): "The game is {version}. This file needs {since} or newer.", "当前游戏为 {version}。此文件需要 {since} 或更新版本。", "目前遊戲為 {version}。此檔案需要 {since} 或更新版本。", "ゲームは {version} です。このファイルには {since} 以降が必要です。", "게임은 {version}입니다. 이 파일에는 {since} 이상이 필요합니다.",
        "El juego es {version}. Este archivo necesita {since} o superior.", "Версия игры {version}. Этому файлу нужна {since} или новее.", "O jogo é {version}. Este arquivo precisa de {since} ou mais novo.", "Το παιχνίδι είναι {version}. Αυτό το αρχείο χρειάζεται {since} ή νεότερο.",
        "Das Spiel ist {version}. Diese Datei braucht {since} oder neuer.", "Le jeu est en {version}. Ce fichier nécessite {since} ou plus récent.", "Le jeu est en {version}. Ce fichier nécessite {since} ou plus récent.", "Gra ma wersję {version}. Ten plik wymaga {since} lub nowszej.", "Версія гри {version}. Цьому файлу потрібна {since} або новіша.";
    presses_left(left: u8, s: &str): "Press {left} more time{s} to enable Mod Editor", "再按 {left} 次即可启用模组编辑器", "再按 {left} 次即可啟用模組編輯器", "あと {left} 回押すとMODエディターが有効になります", "{left}번 더 누르면 모드 편집기가 활성화됩니다",
        "Pulsaciones restantes para activar el Editor de mods: {left}", "Осталось нажатий до включения редактора модов: {left}", "Toques restantes para ativar o Editor de mods: {left}", "Πατήματα που απομένουν για την ενεργοποίηση του Επεξεργαστή mod: {left}",
        "Noch {left}-mal drücken, um den Mod-Editor zu aktivieren", "Appuis restants pour activer l'éditeur de mods : {left}", "Clics restants pour activer l'éditeur de mods : {left}", "Pozostałe naciśnięcia do włączenia Edytora modów: {left}", "Залишилося натискань до ввімкнення редактора модів: {left}";
    rolled_back(names: &str): "Rolled back an unfinished change: {names}", "已回滚未完成的更改：{names}", "已回復未完成的變更：{names}", "未完了の変更を取り消しました：{names}", "완료되지 않은 변경 사항을 되돌렸습니다: {names}",
        "Se deshizo un cambio sin terminar: {names}", "Отменено незавершённое изменение: {names}", "Uma alteração incompleta foi desfeita: {names}", "Αναιρέθηκε μια ημιτελής αλλαγή: {names}",
        "Unvollständige Änderung zurückgenommen: {names}", "Modification inachevée annulée : {names}", "Modification inachevée annulée : {names}", "Cofnięto niedokończoną zmianę: {names}", "Скасовано незавершену зміну: {names}";
    links_restored(pilots: usize, files: usize): "Game folder changed. Restored pilots: {pilots}, user files: {files}.", "游戏文件夹已更改。已恢复 {pilots} 名驾驶员、{files} 个用户文件。", "遊戲資料夾已變更。已還原 {pilots} 名駕駛員、{files} 個使用者檔案。", "ゲームフォルダーが変わりました。パイロット {pilots} 人、ユーザーファイル {files} 件を元に戻しました。", "게임 폴더가 변경되었습니다. 파일럿 {pilots}명, 사용자 파일 {files}개를 복원했습니다.",
        "Se cambió la carpeta del juego. Pilotos restaurados: {pilots}; archivos de usuario: {files}.", "Папка игры изменена. Восстановлено пилотов: {pilots}; файлов пользователя: {files}.", "A pasta do jogo mudou. Pilotos restaurados: {pilots}; arquivos do usuário: {files}.", "Ο φάκελος του παιχνιδιού άλλαξε. Πιλότοι που επαναφέρθηκαν: {pilots}· αρχεία χρήστη: {files}.",
        "Spielordner geändert. Wiederhergestellte Piloten: {pilots}; Benutzerdateien: {files}.", "Dossier du jeu modifié. Pilotes rétablis : {pilots} ; fichiers perso : {files}.", "Dossier du jeu modifié. Pilotes rétablis : {pilots}; fichiers perso : {files}.", "Zmieniono folder gry. Przywróceni piloci: {pilots}; pliki użytkownika: {files}.", "Теку гри змінено. Відновлено пілотів: {pilots}; файлів користувача: {files}.";
    restore_waiting(pilots: usize, files: usize): "Waiting for the game to close to restore pilots: {pilots}, user files: {files}.", "游戏关闭后将恢复 {pilots} 名驾驶员和 {files} 个用户文件。", "遊戲關閉後將還原 {pilots} 名駕駛員和 {files} 個使用者檔案。", "ゲーム終了後にパイロット {pilots} 人とユーザーファイル {files} 件を元に戻します。", "게임이 종료되면 파일럿 {pilots}명과 사용자 파일 {files}개를 복원합니다.",
        "Esperando a que se cierre el juego para restaurar. Pilotos: {pilots}; archivos de usuario: {files}.", "Восстановление начнётся после закрытия игры. Пилотов: {pilots}; файлов пользователя: {files}.", "Aguardando o jogo fechar para restaurar. Pilotos: {pilots}; arquivos do usuário: {files}.", "Αναμονή να κλείσει το παιχνίδι για την επαναφορά. Πιλότοι: {pilots}· αρχεία χρήστη: {files}.",
        "Wiederherstellung erfolgt, sobald das Spiel geschlossen ist. Piloten: {pilots}; Benutzerdateien: {files}.", "En attente de la fermeture du jeu pour rétablir. Pilotes : {pilots} ; fichiers perso : {files}.", "En attente de la fermeture du jeu pour rétablir. Pilotes : {pilots}; fichiers perso : {files}.", "Przywrócenie nastąpi po zamknięciu gry. Piloci: {pilots}; pliki użytkownika: {files}.", "Відновлення почнеться після закриття гри. Пілотів: {pilots}; файлів користувача: {files}.";
    restore_unreachable(pilots: usize, files: usize): "Not restored yet because the source cannot be reached. Pilots: {pilots}, user files: {files}.", "来源无法访问，尚未恢复。驾驶员：{pilots}，用户文件：{files}。", "來源無法存取，尚未還原。駕駛員：{pilots}，使用者檔案：{files}。", "元のファイルにアクセスできないため、まだ戻していません。パイロット：{pilots}、ユーザーファイル：{files}。", "원본에 접근할 수 없어 아직 복원하지 않았습니다. 파일럿: {pilots}, 사용자 파일: {files}.",
        "Aún sin restaurar porque no se puede acceder al origen. Pilotos: {pilots}; archivos de usuario: {files}.", "Пока не восстановлено: источник недоступен. Пилотов: {pilots}; файлов пользователя: {files}.", "Ainda não restaurado porque não é possível acessar a origem. Pilotos: {pilots}; arquivos do usuário: {files}.", "Δεν έγινε ακόμη επαναφορά, επειδή δεν υπάρχει πρόσβαση στην προέλευση. Πιλότοι: {pilots}· αρχεία χρήστη: {files}.",
        "Noch nicht wiederhergestellt, weil die Quelle nicht erreichbar ist. Piloten: {pilots}; Benutzerdateien: {files}.", "Pas encore rétablis, car la source est inaccessible. Pilotes : {pilots} ; fichiers perso : {files}.", "Pas encore rétablis, car la source est inaccessible. Pilotes : {pilots}; fichiers perso : {files}.", "Jeszcze nie przywrócono, bo źródło jest niedostępne. Piloci: {pilots}; pliki użytkownika: {files}.", "Ще не відновлено: джерело недоступне. Пілотів: {pilots}; файлів користувача: {files}.";
    not_restored(name: &str): "{name} was not restored: the new game folder already has one of that name.", "未恢复 {name}：新的游戏文件夹中已有同名项。", "未還原 {name}：新的遊戲資料夾中已有同名項目。", "{name} は元に戻していません。新しいゲームフォルダーに同じ名前のものがあります。", "{name}을(를) 복원하지 않았습니다. 새 게임 폴더에 같은 이름이 이미 있습니다.",
        "No se restauró {name}: la nueva carpeta del juego ya tiene uno con ese nombre.", "{name} не восстановлено: в новой папке игры уже есть объект с таким именем.", "{name} não foi restaurado: a nova pasta do jogo já tem um com esse nome.", "Το {name} δεν επαναφέρθηκε: ο νέος φάκελος του παιχνιδιού έχει ήδη κάτι με αυτό το όνομα.",
        "{name} wurde nicht wiederhergestellt: Im neuen Spielordner gibt es diesen Namen bereits.", "{name} n'a pas été rétabli : le nouveau dossier du jeu contient déjà un élément de ce nom.", "{name} n'a pas été rétabli : le nouveau dossier du jeu contient déjà un élément de ce nom.", "Nie przywrócono {name}: w nowym folderze gry jest już element o tej nazwie.", "{name} не відновлено: у новій теці гри вже є об'єкт із такою назвою.";
    restore_gone(name: &str): "{name} was not restored: it was renamed or deleted.", "未恢复 {name}：它已被重命名或删除。", "未還原 {name}：它已被重新命名或刪除。", "{name} は元に戻していません。名前が変更されたか削除されました。", "{name}을(를) 복원하지 않았습니다. 이름이 바뀌었거나 삭제되었습니다.",
        "No se restauró {name}: se le cambió el nombre o se eliminó.", "{name} не восстановлено: объект переименован или удалён.", "{name} não foi restaurado: ele foi renomeado ou excluído.", "Το {name} δεν επαναφέρθηκε: μετονομάστηκε ή διαγράφηκε.",
        "{name} wurde nicht wiederhergestellt: Es wurde umbenannt oder gelöscht.", "{name} n'a pas été rétabli : il a été renommé ou supprimé.", "{name} n'a pas été rétabli : il a été renommé ou supprimé.", "Nie przywrócono {name}: zmieniono jego nazwę lub go usunięto.", "{name} не відновлено: його перейменовано або видалено.";
    profile_applied(name: &str, on: usize, s: &str): "Profile {name}: {on} mod{s} ticked. Launch applies it.", "配置档 {name}：已勾选 {on} 个模组。启动时应用。", "設定檔 {name}：已勾選 {on} 個模組。啟動時套用。", "プロファイル {name}：MOD {on} 件にチェック。起動時に適用されます。", "프로필 {name}: 모드 {on}개 체크됨. 실행 시 적용됩니다.",
        "Perfil {name}: mods marcados: {on}. Se aplica al Iniciar.", "Профиль {name}: отмечено модов: {on}. Применяется при запуске.", "Perfil {name}: mods marcados: {on}. Iniciar aplica.", "Προφίλ {name}: επιλεγμένα mod: {on}. Εφαρμόζεται με την Εκκίνηση.",
        "Profil {name}: angehakte Mods: {on}. Starten wendet es an.", "Profil {name} : mods cochés : {on}. Lancer l'applique.", "Profil {name} : mods cochés : {on}. Démarrer l'applique.", "Profil {name}: zaznaczone mody: {on}. Uruchom go stosuje.", "Профіль {name}: позначено модів: {on}. Застосовується під час запуску.";
    refreshed(mods: usize, linked: usize, pilots: usize): "Refreshed: {mods} mods, {linked} linked, {pilots} pilots.", "已刷新：{mods} 个模组，{linked} 个已链接，{pilots} 名驾驶员。", "已重新整理：{mods} 個模組，{linked} 個已連結，{pilots} 名駕駛員。", "更新しました：MOD {mods} 件、リンク {linked} 件、パイロット {pilots} 人。", "새로고침됨: 모드 {mods}개, 링크됨 {linked}개, 파일럿 {pilots}명.",
        "Actualizado. Mods: {mods}; enlazados: {linked}; pilotos: {pilots}.", "Обновлено. Модов: {mods}; подключено: {linked}; пилотов: {pilots}.", "Atualizado. Mods: {mods}; vinculados: {linked}; pilotos: {pilots}.", "Ανανεώθηκε. Mod: {mods}· συνδεδεμένα: {linked}· πιλότοι: {pilots}.",
        "Aktualisiert. Mods: {mods}; verknüpft: {linked}; Piloten: {pilots}.", "Actualisé. Mods : {mods} ; liés : {linked} ; pilotes : {pilots}.", "Actualisé. Mods : {mods}; liés : {linked}; pilotes : {pilots}.", "Odświeżono. Mody: {mods}; podłączone: {linked}; piloci: {pilots}.", "Оновлено. Модів: {mods}; підключено: {linked}; пілотів: {pilots}.";
    saved_pilot(name: &str): "Saved {name}.", "已保存 {name}。", "已儲存 {name}。", "{name} を保存しました。", "{name}을(를) 저장했습니다.",
        "Se guardó {name}.", "Сохранено: {name}.", "{name} salvo.", "Αποθηκεύτηκε το {name}.",
        "{name} gespeichert.", "{name} enregistré.", "{name} enregistré.", "Zapisano {name}.", "Збережено {name}.";
    not_in_folder_now(id: &str): "{id} is not in the mods folder right now", "{id} 目前不在模组文件夹中", "{id} 目前不在模組資料夾中", "{id} は現在MODフォルダーにありません", "{id}이(가) 지금 모드 폴더에 없습니다",
        "{id} no está ahora mismo en la carpeta de mods", "{id} сейчас отсутствует в папке модов", "{id} não está na pasta de mods no momento", "Το {id} δεν βρίσκεται τώρα στον φάκελο mod",
        "{id} ist gerade nicht im Mod-Ordner", "{id} n'est pas dans le dossier des mods pour le moment", "{id} n'est pas dans le dossier des mods pour le moment", "{id} nie ma teraz w folderze modów", "{id} зараз немає в теці модів";
    saved_item(what: &str, name: &str): "Saved {what} in {name}.", "已在 {name} 中保存 {what}。", "已在 {name} 中儲存 {what}。", "{name} の {what} を保存しました。", "{name}의 {what}을(를) 저장했습니다.",
        "Se guardó {what} en {name}.", "Сохранено: {what} в {name}.", "{what} salvo em {name}.", "Αποθηκεύτηκε το {what} στο {name}.",
        "{what} in {name} gespeichert.", "{what} enregistré dans {name}.", "{what} enregistré dans {name}.", "Zapisano {what} w {name}.", "Збережено: {what} у {name}.";
    restore_item_q(name: &str): "Restore the original {name}?", "要恢复 {name} 的原始文件吗？", "要復原 {name} 的原始檔案嗎？", "{name} をオリジナルに戻しますか？", "{name}을(를) 원본으로 복원할까요?",
        "¿Restaurar el {name} original?", "Восстановить оригинал {name}?", "Restaurar o {name} original?", "Επαναφορά του αρχικού {name};",
        "Original von {name} wiederherstellen?", "Restaurer {name} d'origine ?", "Restaurer {name} d'origine?", "Przywrócić oryginalny {name}?", "Відновити оригінал {name}?";
    overwrite_q(name: &str): "Overwrite the defaults for {name}?", "要覆盖 {name} 的默认值吗？", "要覆蓋 {name} 的預設值嗎？", "{name} のデフォルトを上書きしますか？", "{name}의 기본값을 덮어쓸까요?",
        "¿Sobrescribir los valores predeterminados de {name}?", "Перезаписать значения по умолчанию для {name}?", "Sobrescrever os padrões de {name}?", "Αντικατάσταση των προεπιλογών του {name};",
        "Standardwerte für {name} überschreiben?", "Remplacer les valeurs par défaut de {name} ?", "Remplacer les valeurs par défaut de {name}?", "Nadpisać domyślne wartości dla {name}?", "Перезаписати типові значення для {name}?";
    defaults_overwritten(what: &str): "Saved the current values of {what} as its new default.", "已将 {what} 的当前数值保存为新的默认值。", "已將 {what} 的目前數值儲存為新的預設值。", "{what} の現在の値を新しいデフォルトとして保存しました。", "{what}의 현재 값을 새 기본값으로 저장했습니다.",
        "Los valores actuales de {what} se guardaron como los nuevos predeterminados.", "Текущие значения {what} сохранены как новые по умолчанию.", "Os valores atuais de {what} foram salvos como o novo padrão.", "Οι τρέχουσες τιμές του {what} αποθηκεύτηκαν ως νέα προεπιλογή.",
        "Die aktuellen Werte von {what} sind jetzt der neue Standard.", "Les valeurs actuelles de {what} sont la nouvelle référence.", "Les valeurs actuelles de {what} sont la nouvelle référence.", "Zapisano bieżące wartości {what} jako nowe domyślne.", "Поточні значення {what} збережено як нові типові.";
    restored_item(what: &str, name: &str): "Restored {what} in {name}.", "已在 {name} 中恢复 {what}。", "已在 {name} 中復原 {what}。", "{name} の {what} を元に戻しました。", "{name}의 {what}을(를) 복원했습니다.",
        "Se restauró {what} en {name}.", "Восстановлено: {what} в {name}.", "{what} restaurado em {name}.", "Έγινε επαναφορά του {what} στο {name}.",
        "{what} in {name} wiederhergestellt.", "{what} restauré dans {name}.", "{what} restauré dans {name}.", "Przywrócono {what} w {name}.", "Відновлено: {what} у {name}.";
    saved_manifest(name: &str): "Saved mod.json in {name}.", "已保存 {name} 的 mod.json。", "已儲存 {name} 的 mod.json。", "{name} の mod.json を保存しました。", "{name}의 mod.json을 저장했습니다.",
        "Se guardó mod.json en {name}.", "mod.json сохранён в {name}.", "mod.json salvo em {name}.", "Το mod.json αποθηκεύτηκε στο {name}.",
        "mod.json in {name} gespeichert.", "mod.json enregistré dans {name}.", "mod.json enregistré dans {name}.", "Zapisano mod.json w {name}.", "mod.json збережено в {name}.";
    item_and_manifest(id: &str): "{id} and mod.json", "{id} 和 mod.json", "{id} 和 mod.json", "{id} と mod.json", "{id} 및 mod.json",
        "{id} y mod.json", "{id} и mod.json", "{id} e mod.json", "{id} και mod.json",
        "{id} und mod.json", "{id} et mod.json", "{id} et mod.json", "{id} i mod.json", "{id} і mod.json";
    needs_full(max: usize): "A mod can need at most {max} mods.", "一个模组最多只能依赖 {max} 个模组。", "一個模組最多只能相依 {max} 個模組。", "必要なMODは {max} 件までです。", "필요한 모드는 최대 {max}개까지입니다.",
        "Un mod puede necesitar como máximo {max} mods.", "Моду может требоваться не более {max} модов.", "Um mod pode precisar de no máximo {max} mods.", "Ένα mod μπορεί να χρειάζεται το πολύ {max} mod.",
        "Ein Mod kann höchstens {max} Mods benötigen.", "Un mod peut nécessiter {max} mods au plus.", "Un mod peut nécessiter {max} mods au plus.", "Mod może wymagać najwyżej {max} modów.", "Мод може потребувати щонайбільше {max} модів.";
    needs_old_game(version: &str, since: &str): "The game is {version}. It reads the mods a mod needs from {since}.", "当前游戏为 {version}。从 {since} 起才会读取模组的依赖。", "目前遊戲為 {version}。從 {since} 起才會讀取模組的相依模組。", "ゲームは {version} です。必要なMODの指定は {since} 以降で読み込まれます。", "게임은 {version}입니다. 필요한 모드는 {since}부터 읽습니다.",
        "El juego es {version}. Lee los mods que un mod necesita desde la {since}.", "Версия игры {version}. Зависимости модов она читает с {since}.", "O jogo é {version}. Ele lê os mods de que um mod precisa a partir da {since}.", "Το παιχνίδι είναι {version}. Διαβάζει τα mod που χρειάζεται ένα mod από την {since}.",
        "Das Spiel ist {version}. Benötigte Mods liest es ab {since}.", "Le jeu est en {version}. Il lit les dépendances d'un mod à partir de {since}.", "Le jeu est en {version}. Il lit les dépendances d'un mod à partir de {since}.", "Gra ma wersję {version}. Wymagane mody odczytuje od {since}.", "Версія гри {version}. Залежності модів вона читає з {since}.";
    sound_refused(name: &str, why: &str): "{name} was not added: {why}.", "未添加 {name}：{why}。", "未加入 {name}：{why}。", "{name} は追加されませんでした：{why}。", "{name}을(를) 추가하지 않았습니다: {why}.",
        "No se añadió {name}: {why}.", "{name} не добавлен: {why}.", "{name} não foi adicionado: {why}.", "Το {name} δεν προστέθηκε: {why}.",
        "{name} wurde nicht hinzugefügt: {why}.", "{name} n'a pas été ajouté : {why}.", "{name} n'a pas été ajouté : {why}.", "Nie dodano {name}: {why}.", "{name} не додано: {why}.";
    model_added(name: &str): "{name} is added to the mod when you save.", "{name} 将在保存时添加到模组。", "{name} 將在儲存時加入模組。", "{name} は保存時にMODに追加されます。", "{name}이(가) 저장할 때 모드에 추가됩니다.",
        "{name} se añade al mod al guardar.", "{name} добавится в мод при сохранении.", "{name} é adicionado ao mod quando você salvar.", "Το {name} προστίθεται στο mod όταν αποθηκεύσετε.",
        "{name} wird beim Speichern zum Mod hinzugefügt.", "{name} sera ajouté au mod à l'enregistrement.", "{name} sera ajouté au mod à l'enregistrement.", "{name} zostanie dodany do moda przy zapisie.", "{name} буде додано до мода під час збереження.";
    model_heavy(triangles: &str): "This model has {triangles} triangles and may cost frame rate.", "此模型有 {triangles} 个三角形，可能会降低帧率。", "此模型有 {triangles} 個三角形，可能會降低幀率。", "このモデルの三角形は {triangles} 個あり、フレームレートが下がる可能性があります。", "이 모델은 삼각형이 {triangles}개라서 프레임 속도가 떨어질 수 있습니다.",
        "Este modelo tiene {triangles} triángulos y puede bajar la tasa de fotogramas.", "Треугольников в этой модели: {triangles}. Это может снизить частоту кадров.", "Este modelo tem {triangles} triângulos e pode reduzir a taxa de quadros.", "Αυτό το μοντέλο έχει {triangles} τρίγωνα και μπορεί να μειώσει τον ρυθμό καρέ.",
        "Dieses Modell hat {triangles} Dreiecke und kann die Bildrate senken.", "Ce modèle a {triangles} triangles et peut réduire la fréquence d'images.", "Ce modèle a {triangles} triangles et peut réduire la fréquence d'images.", "Liczba trójkątów w tym modelu: {triangles}. Może to obniżyć liczbę klatek na sekundę.", "Трикутників у цій моделі: {triangles}. Це може знизити частоту кадрів.";
    model_refused(name: &str, why: &str): "{name} can't be used: {why}", "无法使用 {name}：{why}", "無法使用 {name}：{why}", "{name} は使用できません: {why}", "{name}은(는) 사용할 수 없습니다: {why}",
        "No se puede usar {name}: {why}", "{name} нельзя использовать: {why}", "Não é possível usar {name}: {why}", "Το {name} δεν μπορεί να χρησιμοποιηθεί: {why}",
        "{name} kann nicht verwendet werden: {why}", "{name} est inutilisable : {why}", "{name} est inutilisable : {why}", "Nie można użyć {name}: {why}", "{name} не можна використати: {why}";
    model_file_missing(name: &str): "{name}, which the model needs, is not beside it", "模型所需的 {name} 不在其旁边", "模型所需的 {name} 不在其旁邊", "モデルに必要な {name} が同じ場所にありません", "모델에 필요한 {name}이(가) 옆에 없습니다",
        "{name}, que el modelo necesita, no está junto a él", "{name}, нужный модели, отсутствует рядом с ней", "{name}, de que o modelo precisa, não está ao lado dele", "το {name}, που χρειάζεται το μοντέλο, δεν βρίσκεται δίπλα του",
        "{name}, das das Modell braucht, liegt nicht daneben", "{name}, requis par le modèle, n'est pas à côté de lui", "{name}, requis par le modèle, n'est pas à côté de lui", "{name}, potrzebny modelowi, nie leży obok niego", "{name}, потрібного моделі, немає поруч із нею";
    model_file_outside(name: &str): "the model names {name}, which is outside its folder", "模型引用了文件夹之外的 {name}", "模型參照了資料夾之外的 {name}", "モデルがフォルダー外の {name} を参照しています", "모델이 폴더 밖의 {name}을(를) 참조합니다",
        "el modelo nombra {name}, que está fuera de su carpeta", "модель ссылается на {name} вне своей папки", "o modelo cita {name}, que está fora da pasta dele", "το μοντέλο αναφέρει το {name}, που είναι έξω από τον φάκελό του",
        "das Modell verweist auf {name} außerhalb seines Ordners", "le modèle cite {name}, qui est hors de son dossier", "le modèle cite {name}, qui est hors de son dossier", "model wskazuje {name} spoza swojego folderu", "модель посилається на {name} поза своєю текою";
    sound_added(name: &str, seconds: f64): "{name} ({seconds:.1} s) is added to the mod when you save.", "{name}（{seconds:.1} 秒）将在保存时添加到模组。", "{name}（{seconds:.1} 秒）將在儲存時加入模組。", "{name}（{seconds:.1} 秒）は保存時にMODに追加されます。", "{name}({seconds:.1}초)이(가) 저장할 때 모드에 추가됩니다.",
        "{name} ({seconds:.1} s) se añadirá al mod al guardar.", "{name} ({seconds:.1} с) будет добавлен в мод при сохранении.", "{name} ({seconds:.1} s) será adicionado ao mod ao salvar.", "Το {name} ({seconds:.1} δ) θα προστεθεί στο mod κατά την αποθήκευση.",
        "{name} ({seconds:.1} s) wird beim Speichern zum Mod hinzugefügt.", "{name} ({seconds:.1} s) sera ajouté au mod à l'enregistrement.", "{name} ({seconds:.1} s) sera ajouté au mod à l'enregistrement.", "{name} ({seconds:.1} s) zostanie dodany do moda przy zapisie.", "{name} ({seconds:.1} с) буде додано в мод під час збереження.";
    pilot_in(name: &str): "Pilot {name} is in the game.", "驾驶员 {name} 已加入游戏。", "駕駛員 {name} 已加入遊戲。", "パイロット {name} をゲームに入れました。", "파일럿 {name}이(가) 게임에 들어갔습니다.",
        "El piloto {name} está en el juego.", "Пилот {name} добавлен в игру.", "O piloto {name} está no jogo.", "Ο πιλότος {name} είναι στο παιχνίδι.",
        "Pilot {name} ist im Spiel.", "Le pilote {name} est dans le jeu.", "Le pilote {name} est dans le jeu.", "Pilot {name} jest w grze.", "Пілот {name} у грі.";
    pilot_out(name: &str): "Pilot {name} is out of the game.", "驾驶员 {name} 已从游戏中移出。", "駕駛員 {name} 已從遊戲中移出。", "パイロット {name} をゲームから外しました。", "파일럿 {name}이(가) 게임에서 빠졌습니다.",
        "El piloto {name} está fuera del juego.", "Пилот {name} убран из игры.", "O piloto {name} está fora do jogo.", "Ο πιλότος {name} βγήκε από το παιχνίδι.",
        "Pilot {name} ist nicht mehr im Spiel.", "Le pilote {name} est retiré du jeu.", "Le pilote {name} est retiré du jeu.", "Pilot {name} został usunięty z gry.", "Пілота {name} прибрано з гри.";
    pilots_in(n: usize): "{n} pilots are in the game.", "{n} 名驾驶员已加入游戏。", "{n} 名駕駛員已加入遊戲。", "{n} 人のパイロットをゲームに入れました。", "파일럿 {n}명이 게임에 들어갔습니다.",
        "Pilotos en el juego: {n}.", "Пилотов добавлено в игру: {n}.", "Pilotos no jogo: {n}.", "Πιλότοι στο παιχνίδι: {n}.",
        "Piloten im Spiel: {n}.", "Pilotes dans le jeu : {n}.", "Pilotes dans le jeu : {n}.", "Piloci w grze: {n}.", "Пілотів у грі: {n}.";
    pilots_out(n: usize): "{n} pilots are out of the game.", "{n} 名驾驶员已从游戏中移出。", "{n} 名駕駛員已從遊戲中移出。", "{n} 人のパイロットをゲームから外しました。", "파일럿 {n}명이 게임에서 빠졌습니다.",
        "Pilotos fuera del juego: {n}.", "Пилотов убрано из игры: {n}.", "Pilotos fora do jogo: {n}.", "Πιλότοι εκτός παιχνιδιού: {n}.",
        "Aus dem Spiel entfernte Piloten: {n}.", "Pilotes retirés du jeu : {n}.", "Pilotes retirés du jeu : {n}.", "Piloci usunięci z gry: {n}.", "Пілотів прибрано з гри: {n}.";
    mod_not_deleted(name: &str, why: &str): "{name}: {why}. The mod was not deleted.", "{name}：{why}。模组未删除。", "{name}：{why}。模組未刪除。", "{name}：{why}。MODは削除していません。", "{name}: {why}. 모드를 삭제하지 않았습니다.",
        "{name}: {why}. No se eliminó el mod.", "{name}: {why}. Мод не удалён.", "{name}: {why}. O mod não foi excluído.", "{name}: {why}. Το mod δεν διαγράφηκε.",
        "{name}: {why}. Der Mod wurde nicht gelöscht.", "{name} : {why}. Le mod n'a pas été supprimé.", "{name} : {why}. Le mod n'a pas été supprimé.", "{name}: {why}. Moda nie usunięto.", "{name}: {why}. Мод не видалено.";
    deleted_mods(n: usize, s: &str): "Deleted {n} mod{s}.", "已删除 {n} 个模组。", "已刪除 {n} 個模組。", "MODを {n} 件削除しました。", "모드 {n}개를 삭제했습니다.",
        "Mods eliminados: {n}.", "Удалено модов: {n}.", "Mods excluídos: {n}.", "Mod που διαγράφηκαν: {n}.",
        "Gelöschte Mods: {n}.", "Mods supprimés : {n}.", "Mods supprimés : {n}.", "Usunięte mody: {n}.", "Видалено модів: {n}.";
    deleted_version(name: &str, version: &str): "Deleted {name} {version}.", "已删除 {name} {version}。", "已刪除 {name} {version}。", "{name} {version} を削除しました。", "{name} {version}을(를) 삭제했습니다.",
        "Se eliminó {name} {version}.", "Удалено: {name} {version}.", "{name} {version} foi excluído.", "Διαγράφηκε: {name} {version}.",
        "{name} {version} gelöscht.", "{name} {version} supprimé.", "{name} {version} supprimé.", "Usunięto {name} {version}.", "Видалено: {name} {version}.";
    deleted_pilots(n: usize, s: &str): "Deleted {n} pilot{s}.", "已删除 {n} 名驾驶员。", "已刪除 {n} 名駕駛員。", "パイロットを {n} 人削除しました。", "파일럿 {n}명을 삭제했습니다.",
        "Pilotos eliminados: {n}.", "Удалено пилотов: {n}.", "Pilotos excluídos: {n}.", "Πιλότοι που διαγράφηκαν: {n}.",
        "Gelöschte Piloten: {n}.", "Pilotes supprimés : {n}.", "Pilotes supprimés : {n}.", "Usunięci piloci: {n}.", "Видалено пілотів: {n}.";
    source_missing(id: &str): "{id}: source missing from the mods folder, its link was left as it is", "{id}：模组文件夹中缺少源文件，链接保持原样", "{id}：模組資料夾中缺少來源檔案，連結維持原狀", "{id}：MODフォルダーに元ファイルがないため、リンクはそのままにしました", "{id}: 모드 폴더에 원본이 없어 링크를 그대로 두었습니다",
        "{id}: falta el origen en la carpeta de mods; su enlace se dejó como estaba", "{id}: исходник отсутствует в папке модов, ссылка оставлена как есть", "{id}: origem ausente na pasta de mods; o link foi mantido como estava", "{id}: λείπει η πηγή από τον φάκελο mod, ο σύνδεσμος έμεινε ως είχε",
        "{id}: Quelle fehlt im Mod-Ordner, der Link blieb unverändert", "{id} : source absente du dossier des mods, le lien est resté tel quel", "{id} : source absente du dossier des mods, le lien est resté tel quel", "{id}: brak źródła w folderze modów, dowiązanie pozostawiono", "{id}: у теці модів немає джерела, посилання залишено як є";
    build_deployed(id: &str): "{id}: new build deployed", "{id}：已部署新构建", "{id}：已部署新建置", "{id}：新しいビルドを配置しました", "{id}: 새 빌드가 배포되었습니다",
        "{id}: nueva compilación instalada", "{id}: установлена новая сборка", "{id}: nova compilação instalada", "{id}: εγκαταστάθηκε νέα έκδοση",
        "{id}: neuer Build bereitgestellt", "{id} : nouvelle version installée", "{id} : nouvelle version installée", "{id}: zainstalowano nową kompilację", "{id}: встановлено нову збірку";
    no_longer_there(what: &str): "{what} is no longer there", "{what} 已不存在", "{what} 已不存在", "{what} はもうありません", "{what}이(가) 더 이상 없습니다",
        "{what} ya no está ahí", "{what} больше нет на месте", "{what} não está mais lá", "Το {what} δεν υπάρχει πια εκεί",
        "{what} ist nicht mehr da", "{what} n'est plus là", "{what} n'est plus là", "{what} już tam nie ma", "{what} більше немає на місці";
    explorer_failed(why: &str): "Could not open Explorer: {why}", "无法打开资源管理器：{why}", "無法開啟檔案總管：{why}", "エクスプローラーを開けませんでした：{why}", "탐색기를 열 수 없습니다: {why}",
        "No se pudo abrir el Explorador: {why}", "Не удалось открыть Проводник: {why}", "Não foi possível abrir o Explorador: {why}", "Δεν άνοιξε η Εξερεύνηση: {why}",
        "Explorer konnte nicht geöffnet werden: {why}", "Impossible d'ouvrir l'Explorateur : {why}", "Impossible d'ouvrir l'Explorateur : {why}", "Nie można otworzyć Eksploratora: {why}", "Не вдалося відкрити Провідник: {why}";
    added_pilot(name: &str): "Added pilot {name}. Tick it to use it.", "已添加驾驶员 {name}。勾选后即可使用。", "已新增駕駛員 {name}。勾選後即可使用。", "パイロット {name} を追加しました。使うにはチェックを入れてください。", "파일럿 {name}을(를) 추가했습니다. 사용하려면 체크하세요.",
        "Se añadió el piloto {name}. Márcalo para usarlo.", "Добавлен пилот {name}. Отметьте его, чтобы использовать.", "Piloto {name} adicionado. Marque para usar.", "Προστέθηκε ο πιλότος {name}. Επιλέξτε τον για χρήση.",
        "Pilot {name} hinzugefügt. Anhaken zum Verwenden.", "Pilote {name} ajouté. Cochez-le pour l'utiliser.", "Pilote {name} ajouté. Cochez-le pour l'utiliser.", "Dodano pilota {name}. Zaznacz, aby używać.", "Додано пілота {name}. Позначте, щоб використовувати.";
    added_mod(name: &str): "Added {name}. Tick it, press Launch, then tick it once in the game's MODS menu.", "已添加 {name}。勾选它并按“启动游戏”，然后在游戏的 MODS 菜单中勾选一次。", "已新增 {name}。勾選它並按「啟動遊戲」，然後在遊戲的 MODS 選單中勾選一次。", "{name} を追加しました。チェックして「ゲーム起動」を押し、ゲームの MODS メニューで一度チェックしてください。", "{name}을(를) 추가했습니다. 체크하고 '게임 실행'을 누른 다음 게임의 MODS 메뉴에서 한 번 체크하세요.",
        "Se añadió {name}. Márcalo, pulsa Iniciar y luego márcalo una vez en el menú MODS del juego.", "Добавлен {name}. Отметьте его, нажмите «Запустить», затем один раз отметьте в меню MODS игры.", "{name} adicionado. Marque-o, clique em Iniciar e depois marque-o uma vez no menu MODS do jogo.", "Προστέθηκε το {name}. Επιλέξτε το, πατήστε Εκκίνηση και μετά επιλέξτε το μία φορά στο μενού MODS του παιχνιδιού.",
        "{name} hinzugefügt. Anhaken, Starten klicken, dann einmal im MODS-Menü des Spiels anhaken.", "{name} ajouté. Cochez-le, cliquez sur Lancer, puis cochez-le une fois dans le menu MODS du jeu.", "{name} ajouté. Cochez-le, cliquez sur Démarrer, puis cochez-le une fois dans le menu MODS du jeu.", "Dodano {name}. Zaznacz go, naciśnij Uruchom, a potem zaznacz raz w menu MODS gry.", "Додано {name}. Позначте його, натисніть «Запустити», а потім один раз позначте в меню MODS гри.";
    new_mod(id: &str): "New mod {id}. Tick it, press Launch, then tick it once in the game's MODS menu and restart the game.", "新模组 {id}。勾选它并按“启动游戏”，然后在游戏的 MODS 菜单中勾选一次并重启游戏。", "新模組 {id}。勾選它並按「啟動遊戲」，然後在遊戲的 MODS 選單中勾選一次並重新啟動遊戲。", "新しいMOD {id}。チェックして「ゲーム起動」を押し、ゲームの MODS メニューで一度チェックしてゲームを再起動してください。", "새 모드 {id}. 체크하고 '게임 실행'을 누른 다음 게임의 MODS 메뉴에서 한 번 체크하고 게임을 재시작하세요.",
        "Mod nuevo {id}. Márcalo, pulsa Iniciar, márcalo una vez en el menú MODS del juego y reinicia el juego.", "Новый мод {id}. Отметьте его, нажмите «Запустить», один раз отметьте в меню MODS игры и перезапустите игру.", "Novo mod {id}. Marque-o, clique em Iniciar, marque-o uma vez no menu MODS do jogo e reinicie o jogo.", "Νέο mod {id}. Επιλέξτε το, πατήστε Εκκίνηση, επιλέξτε το μία φορά στο μενού MODS του παιχνιδιού και κάντε επανεκκίνηση.",
        "Neuer Mod {id}. Anhaken, Starten klicken, einmal im MODS-Menü anhaken und das Spiel neu starten.", "Nouveau mod {id}. Cochez-le, cliquez sur Lancer, cochez-le une fois dans le menu MODS du jeu, puis redémarrez.", "Nouveau mod {id}. Cochez-le, cliquez sur Démarrer, cochez-le une fois dans le menu MODS du jeu, puis redémarrez.", "Nowy mod {id}. Zaznacz go, naciśnij Uruchom, zaznacz raz w menu MODS gry i uruchom ją ponownie.", "Новий мод {id}. Позначте його, натисніть «Запустити», один раз позначте в меню MODS гри та перезапустіть гру.";
    mods_folder_now(path: &dyn Display): "Mods folder is now {path}. The next deploy moves the links over.", "模组文件夹现为 {path}。下次部署时链接会一并迁移。", "模組資料夾現為 {path}。下次部署時連結會一併移轉。", "MODフォルダーを {path} にしました。次回の配置でリンクも移ります。", "모드 폴더가 이제 {path}입니다. 다음 배포 시 링크도 함께 이동합니다.",
        "La carpeta de mods ahora es {path}. El próximo despliegue mueve los enlaces.", "Папка модов теперь {path}. При следующей установке ссылки переедут.", "A pasta de mods agora é {path}. A próxima instalação move os links.", "Ο φάκελος mod είναι τώρα {path}. Η επόμενη εγκατάσταση μεταφέρει τους συνδέσμους.",
        "Mod-Ordner ist jetzt {path}. Die nächste Bereitstellung zieht die Links um.", "Le dossier des mods est maintenant {path}. Les liens seront déplacés à la prochaine installation.", "Le dossier des mods est maintenant {path}. Les liens seront déplacés à la prochaine installation.", "Folder modów to teraz {path}. Następna instalacja przeniesie dowiązania.", "Тека модів тепер {path}. Під час наступного встановлення посилання перенесуться.";
    exe_not_there(exe: &str): "{exe} is not in that folder", "该文件夹中没有 {exe}", "該資料夾中沒有 {exe}", "そのフォルダーに {exe} がありません", "그 폴더에 {exe}이(가) 없습니다",
        "{exe} no está en esa carpeta", "В этой папке нет {exe}", "{exe} não está nessa pasta", "Το {exe} δεν υπάρχει σε αυτόν τον φάκελο",
        "{exe} ist nicht in diesem Ordner", "{exe} n'est pas dans ce dossier", "{exe} n'est pas dans ce dossier", "W tym folderze nie ma {exe}", "У цій теці немає {exe}";
    not_a_model(name: &str, why: &str): "{name} was not added. It is not a 3D model ({why}).", "未添加 {name}。它不是 3D 模型（{why}）。", "未加入 {name}。它不是 3D 模型（{why}）。", "{name} は追加されませんでした。3Dモデルではありません（{why}）。", "{name}을(를) 추가하지 않았습니다. 3D 모델이 아닙니다({why}).",
        "No se añadió {name}. No es un modelo 3D ({why}).", "{name} не добавлен. Это не 3D-модель ({why}).", "{name} não foi adicionado. Não é um modelo 3D ({why}).", "Το {name} δεν προστέθηκε. Δεν είναι τρισδιάστατο μοντέλο ({why}).",
        "{name} wurde nicht hinzugefügt. Es ist kein 3D-Modell ({why}).", "{name} n'a pas été ajouté. Ce n'est pas un modèle 3D ({why}).", "{name} n'a pas été ajouté. Ce n'est pas un modèle 3D ({why}).", "Nie dodano {name}. To nie jest model 3D ({why}).", "{name} не додано. Це не 3D-модель ({why}).";
    not_a_glb(path: &dyn Display): "{path}: not a .glb", "{path}：不是 .glb 文件", "{path}：不是 .glb 檔案", "{path}：.glb ではありません", "{path}: .glb가 아닙니다",
        "{path}: no es un .glb", "{path}: не .glb", "{path}: não é um .glb", "{path}: δεν είναι .glb",
        "{path}: keine .glb", "{path} : pas un .glb", "{path} : pas un .glb", "{path}: to nie .glb", "{path}: не .glb";
    already_in_pilots(name: &str): "{name} is already in the pilots folder", "{name} 已在驾驶员文件夹中", "{name} 已在駕駛員資料夾中", "{name} はすでにパイロットフォルダーにあります", "{name}이(가) 이미 파일럿 폴더에 있습니다",
        "{name} ya está en la carpeta de pilotos", "{name} уже есть в папке пилотов", "{name} já está na pasta de pilotos", "Το {name} υπάρχει ήδη στον φάκελο πιλότων",
        "{name} ist schon im Pilotenordner", "{name} est déjà dans le dossier des pilotes", "{name} est déjà dans le dossier des pilotes", "{name} jest już w folderze pilotów", "{name} вже є в теці пілотів";
    many_models(name: &str): "{name} has more than one model in the pilots folder; keep one", "{name} 在驾驶员文件夹中有多个模型，请只保留一个", "{name} 在駕駛員資料夾中有多個模型，請只保留一個", "{name} のモデルがパイロットフォルダーに複数あります。1つだけ残してください", "{name}의 모델이 파일럿 폴더에 여러 개 있습니다. 하나만 남기세요",
        "{name} tiene más de un modelo en la carpeta de pilotos; deja solo uno", "У {name} в папке пилотов несколько моделей; оставьте одну", "{name} tem mais de um modelo na pasta de pilotos; mantenha só um", "Το {name} έχει περισσότερα από ένα μοντέλα στον φάκελο πιλότων· κρατήστε ένα",
        "{name} hat mehr als ein Modell im Pilotenordner; behalte nur eines", "{name} a plusieurs modèles dans le dossier des pilotes ; gardez-en un", "{name} a plusieurs modèles dans le dossier des pilotes; gardez-en un", "{name} ma w folderze pilotów więcej niż jeden model; zostaw jeden", "У {name} в теці пілотів кілька моделей; залиште одну";
    in_the_way(old: &dyn Display, new: &dyn Display): "{old} is in the way of {new}; remove one", "{old} 与 {new} 冲突，请删除其中一个", "{old} 與 {new} 衝突，請刪除其中一個", "{old} と {new} が重複しています。どちらかを削除してください", "{old}이(가) {new}와(과) 겹칩니다. 하나를 제거하세요",
        "{old} estorba a {new}; quita uno", "{old} мешает {new}; удалите один из них", "{old} está no caminho de {new}; remova um", "Το {old} εμποδίζει το {new}· αφαιρέστε ένα",
        "{old} steht {new} im Weg; entferne eines", "{old} gêne {new} ; retirez-en un", "{old} gêne {new}; retirez-en un", "{old} koliduje z {new}; usuń jeden", "{old} заважає {new}; приберіть один із них";
    no_model_for(name: &str): "{name}: no model in the pilots folder", "{name}：驾驶员文件夹中没有模型", "{name}：駕駛員資料夾中沒有模型", "{name}：パイロットフォルダーにモデルがありません", "{name}: 파일럿 폴더에 모델이 없습니다",
        "{name}: no hay modelo en la carpeta de pilotos", "{name}: нет модели в папке пилотов", "{name}: não há modelo na pasta de pilotos", "{name}: δεν υπάρχει μοντέλο στον φάκελο πιλότων",
        "{name}: kein Modell im Pilotenordner", "{name} : aucun modèle dans le dossier des pilotes", "{name} : aucun modèle dans le dossier des pilotes", "{name}: brak modelu w folderze pilotów", "{name}: немає моделі в теці пілотів";
    foreign_link(name: &str): "{name} is a link this manager did not make, so it was left alone", "{name} 是并非本管理器创建的链接，因此未做改动", "{name} 是並非本管理器建立的連結，因此未做變更", "{name} はこのマネージャーが作ったリンクではないため、そのままにしました", "{name}은(는) 이 매니저가 만들지 않은 링크라서 그대로 두었습니다",
        "{name} es un enlace que este gestor no creó, así que no se tocó", "{name} — ссылка, созданная не этим менеджером, поэтому она не тронута", "{name} é um link que este gerenciador não criou, então foi mantido", "Το {name} είναι σύνδεσμος που δεν δημιούργησε αυτός ο διαχειριστής, οπότε δεν πειράχτηκε",
        "{name} ist ein Link, den dieser Manager nicht erstellt hat, und blieb unangetastet", "{name} est un lien que ce gestionnaire n'a pas créé : il n'a pas été touché", "{name} est un lien que ce gestionnaire n'a pas créé : il n'a pas été touché", "{name} to dowiązanie, którego nie utworzył ten menedżer, więc go nie ruszono", "{name} — посилання, яке створив не цей менеджер, тому його не чіпали";
    in_both(name: &str): "{name} is in both the game and the pilots folder; rename or remove one", "{name} 同时存在于游戏和驾驶员文件夹中，请重命名或删除其中一个", "{name} 同時存在於遊戲和駕駛員資料夾中，請重新命名或刪除其中一個", "{name} がゲームとパイロットフォルダーの両方にあります。どちらかの名前を変えるか削除してください", "{name}이(가) 게임과 파일럿 폴더 양쪽에 있습니다. 이름을 바꾸거나 하나를 제거하세요",
        "{name} está tanto en el juego como en la carpeta de pilotos; renombra o quita uno", "{name} есть и в игре, и в папке пилотов; переименуйте или удалите один из них", "{name} está no jogo e também na pasta de pilotos; renomeie ou remova um", "Το {name} υπάρχει και στο παιχνίδι και στον φάκελο πιλότων· μετονομάστε ή αφαιρέστε ένα",
        "{name} ist im Spiel und im Pilotenordner; benenne eines um oder entferne es", "{name} est à la fois dans le jeu et dans le dossier des pilotes ; renommez-en un ou retirez-le", "{name} est à la fois dans le jeu et dans le dossier des pilotes; renommez-en un ou retirez-le", "{name} jest i w grze, i w folderze pilotów; zmień nazwę lub usuń jeden", "{name} є і в грі, і в теці пілотів; перейменуйте або приберіть один із них";
    same_id(extra: &dyn Display, kept: &dyn Display): "{extra}: same mod id and version as {kept}, which is listed instead", "{extra}：与 {kept} 的模组 id 和版本相同，只列出后者", "{extra}：與 {kept} 的模組 id 和版本相同，只列出後者", "{extra}：{kept} とMOD idもバージョンも同じため、そちらだけを表示します", "{extra}: {kept}와(과) 모드 id와 버전이 같아 {kept}만 표시합니다",
        "{extra}: mismo id y versión de mod que {kept}, que se muestra en su lugar", "{extra}: тот же id и та же версия мода, что у {kept}; показан он", "{extra}: mesmo id e versão de mod que {kept}, que é listado no lugar", "{extra}: ίδιο id και έκδοση mod με το {kept}, που εμφανίζεται αντί αυτού",
        "{extra}: gleiche Mod-ID und Version wie {kept}, das stattdessen aufgeführt wird", "{extra} : même id et même version de mod que {kept}, affiché à la place", "{extra} : même id et même version de mod que {kept}, affiché à la place", "{extra}: to samo id i ta sama wersja moda co {kept}, który jest wyświetlany zamiast niego", "{extra}: ті самі id та версія мода, що й у {kept}, показано його";
    bad_mod_id(id: &str): "id \"{id}\" must use only lower case letters, digits, - and _", "id“{id}”只能使用小写字母、数字、- 和 _", "id「{id}」只能使用小寫字母、數字、- 和 _", "id「{id}」に使えるのは英小文字、数字、- と _ だけです", "id '{id}'에는 소문자, 숫자, - 및 _만 사용할 수 있습니다",
        "el id «{id}» solo puede usar minúsculas, dígitos, - y _", "id «{id}» может содержать только строчные латинские буквы, цифры, - и _", "o id “{id}” só pode usar letras minúsculas, dígitos, - e _", "το id «{id}» πρέπει να έχει μόνο πεζά λατινικά, ψηφία, - και _",
        "id „{id}“ darf nur Kleinbuchstaben, Ziffern, - und _ verwenden", "l'id « {id} » ne doit contenir que des minuscules, des chiffres, - et _", "l'id « {id} » ne doit contenir que des minuscules, des chiffres, - et _", "id „{id}” może zawierać tylko małe litery, cyfry, - i _", "id «{id}» може містити лише малі латинські літери, цифри, - та _";
    active_profile_missing(name: &str): "the active profile \"{name}\" is not in the file", "当前配置档“{name}”不在文件中", "目前的設定檔「{name}」不在檔案中", "使用中のプロファイル「{name}」がファイルにありません", "활성 프로필 '{name}'이(가) 파일에 없습니다",
        "el perfil activo «{name}» no está en el archivo", "активного профиля «{name}» нет в файле", "o perfil ativo “{name}” não está no arquivo", "το ενεργό προφίλ «{name}» δεν υπάρχει στο αρχείο",
        "das aktive Profil „{name}“ ist nicht in der Datei", "le profil actif « {name} » n'est pas dans le fichier", "le profil actif « {name} » n'est pas dans le fichier", "aktywnego profilu „{name}” nie ma w pliku", "активного профілю «{name}» немає у файлі";
    sound_too_big(mb: f64, max: u64): "it is {mb:.1} MB, and the game takes up to {max} MB", "文件大小为 {mb:.1} MB，游戏最多支持 {max} MB", "檔案大小為 {mb:.1} MB，遊戲最多支援 {max} MB", "{mb:.1} MB あります。ゲームが扱えるのは {max} MB までです", "{mb:.1} MB이며, 게임은 최대 {max} MB까지 지원합니다",
        "ocupa {mb:.1} MB y el juego admite hasta {max} MB", "размер {mb:.1} МБ, а игра принимает не больше {max} МБ", "tem {mb:.1} MB, e o jogo aceita até {max} MB", "είναι {mb:.1} MB, και το παιχνίδι δέχεται έως {max} MB",
        "{mb:.1} MB groß, das Spiel nimmt bis zu {max} MB", "il pèse {mb:.1} Mo, et le jeu accepte jusqu'à {max} Mo", "il pèse {mb:.1} Mo, et le jeu accepte jusqu'à {max} Mo", "ma {mb:.1} MB, a gra przyjmuje do {max} MB", "розмір {mb:.1} МБ, а гра приймає до {max} МБ";
    wrong_contents(extension: &str): "its contents are not {extension} audio", "文件内容不是 {extension} 音频", "檔案內容不是 {extension} 音訊", "中身が {extension} 音声ではありません", "내용이 {extension} 오디오가 아닙니다",
        "su contenido no es audio {extension}", "содержимое — не аудио {extension}", "o conteúdo não é áudio {extension}", "το περιεχόμενο δεν είναι ήχος {extension}",
        "der Inhalt ist kein {extension}-Audio", "son contenu n'est pas de l'audio {extension}", "son contenu n'est pas de l'audio {extension}", "zawartość to nie dźwięk {extension}", "вміст — не аудіо {extension}";
    cant_play(why: &str): "it can't be played: {why}", "无法播放：{why}", "無法播放：{why}", "再生できません：{why}", "재생할 수 없습니다: {why}",
        "no se puede reproducir: {why}", "не удаётся воспроизвести: {why}", "não é possível tocar: {why}", "δεν αναπαράγεται: {why}",
        "nicht abspielbar: {why}", "lecture impossible : {why}", "lecture impossible : {why}", "nie można odtworzyć: {why}", "не вдається відтворити: {why}";
    damaged_with(why: &dyn Display): "it is damaged ({why})", "文件已损坏（{why}）", "檔案已損毀（{why}）", "壊れています（{why}）", "손상되었습니다({why})",
        "está dañado ({why})", "файл повреждён ({why})", "está danificado ({why})", "είναι κατεστραμμένο ({why})",
        "beschädigt ({why})", "il est endommagé ({why})", "il est endommagé ({why})", "uszkodzony ({why})", "файл пошкоджений ({why})";
    file_too_large(max: u64): "it is larger than {max} bytes", "文件超过 {max} 字节", "檔案超過 {max} 位元組", "{max} バイトを超えています", "{max}바이트를 초과합니다",
        "supera los {max} bytes", "больше {max} байт", "é maior que {max} bytes", "ξεπερνά τα {max} byte",
        "größer als {max} Bytes", "il dépasse {max} octets", "il dépasse {max} octets", "większy niż {max} bajtów", "більший за {max} байтів";

    replacement_added(path: &str, name: &str): "{path} replaced in {name}.", "已在 {name} 中替换 {path}。", "已在 {name} 中取代 {path}。", "{name} で {path} を差し替えました。", "{name}에서 {path}을(를) 교체했습니다.",
        "Se reemplazó {path} en {name}.", "{path} заменён в {name}.", "{path} substituído em {name}.", "Το {path} αντικαταστάθηκε στο {name}.",
        "{path} in {name} ersetzt.", "{path} remplacé dans {name}.", "{path} remplacé dans {name}.", "Podmieniono {path} w {name}.", "{path} замінено в {name}.";
    replacement_wrong_ending(extension: &str): "pick a .{extension} file, like the game's", "请选择与游戏文件相同的 .{extension} 文件", "請選擇與遊戲檔案相同的 .{extension} 檔案", "ゲームと同じ .{extension} ファイルを選んでください", "게임 파일과 같은 .{extension} 파일을 선택하세요",
        "elige un archivo .{extension}, como el del juego", "выберите файл .{extension}, как в игре", "escolha um arquivo .{extension}, como o do jogo", "διαλέξτε αρχείο .{extension}, όπως του παιχνιδιού",
        "wähle eine .{extension}-Datei, wie die des Spiels", "choisissez un fichier .{extension}, comme celui du jeu", "choisissez un fichier .{extension}, comme celui du jeu", "wybierz plik .{extension}, taki jak w grze", "виберіть файл .{extension}, як у грі";
    replacement_too_big(mb: u64, max: u64): "it is {mb} MB, and the manager takes up to {max} MB", "文件大小为 {mb} MB，管理器最多接受 {max} MB", "檔案大小為 {mb} MB，管理器最多接受 {max} MB", "{mb} MB あります。マネージャーが扱えるのは {max} MB までです", "{mb} MB이며, 매니저는 최대 {max} MB까지 받습니다",
        "ocupa {mb} MB y el gestor admite hasta {max} MB", "он занимает {mb} МБ, а менеджер принимает до {max} МБ", "tem {mb} MB, e o gerenciador aceita até {max} MB", "είναι {mb} MB, και ο διαχειριστής δέχεται έως {max} MB",
        "sie ist {mb} MB groß, der Manager nimmt bis zu {max} MB", "il pèse {mb} Mo, et le gestionnaire accepte jusqu'à {max} Mo", "il pèse {mb} Mo, et le gestionnaire accepte jusqu'à {max} Mo", "ma {mb} MB, a menedżer przyjmuje do {max} MB", "він займає {mb} МБ, а менеджер приймає до {max} МБ";
    not_that_picture(extension: &str): "its contents are not a {extension} picture", "文件内容不是 {extension} 图片", "檔案內容不是 {extension} 圖片", "中身が {extension} 画像ではありません", "내용이 {extension} 그림이 아닙니다",
        "su contenido no es una imagen {extension}", "содержимое не является изображением {extension}", "o conteúdo não é uma imagem {extension}", "τα περιεχόμενα δεν είναι εικόνα {extension}",
        "der Inhalt ist kein {extension}-Bild", "son contenu n'est pas une image {extension}", "son contenu n'est pas une image {extension}", "zawartość nie jest obrazem {extension}", "вміст не є зображенням {extension}";
    too_many_pixels(max: u32): "the picture is over {max} px on a side", "图片某一边超过 {max} 像素", "圖片某一邊超過 {max} 像素", "画像の一辺が {max} px を超えています", "그림의 한 변이 {max}px를 넘습니다",
        "la imagen supera los {max} px por lado", "сторона изображения больше {max} px", "a imagem passa de {max} px de lado", "η εικόνα ξεπερνά τα {max} px στη μία πλευρά",
        "das Bild ist an einer Seite größer als {max} px", "l'image dépasse {max} px de côté", "l'image dépasse {max} px de côté", "obraz przekracza {max} px na bok", "сторона зображення більша за {max} px";
    replacement_has_export(path: &str): "The mod has {path}.import, a Godot export, so the game would ignore a plain {path}.", "模组中有 Godot 导出的 {path}.import，游戏会忽略普通的 {path}。", "模組中有 Godot 匯出的 {path}.import，遊戲會忽略一般的 {path}。", "MODには Godot でエクスポートした {path}.import があるため、ゲームは通常の {path} を無視します。", "모드에 Godot에서 내보낸 {path}.import가 있어 게임이 일반 {path} 파일을 무시합니다.",
        "El mod tiene {path}.import, una exportación de Godot, así que el juego ignoraría un {path} suelto.", "В моде есть {path}.import, экспорт Godot, поэтому обычный {path} игра проигнорирует.", "O mod tem {path}.import, uma exportação do Godot, então o jogo ignoraria um {path} comum.", "Το mod έχει το {path}.import, μια εξαγωγή του Godot, οπότε το παιχνίδι θα αγνοούσε ένα απλό {path}.",
        "Der Mod enthält {path}.import, einen Godot-Export, das Spiel würde daher eine einfache {path} ignorieren.", "Le mod contient {path}.import, un export Godot, le jeu ignorerait donc un simple {path}.", "Le mod contient {path}.import, un export Godot, le jeu ignorerait donc un simple {path}.", "Mod ma {path}.import, eksport Godota, więc gra zignorowałaby zwykły {path}.", "У моді є {path}.import, експорт Godot, тому звичайний {path} гра проігнорує.";
    replacement_old_game(version: &str, since: &str): "The game is {version}. It reads plain replacement files from {since}.", "当前游戏为 {version}。从 {since} 起才会读取普通的替换文件。", "目前遊戲為 {version}。從 {since} 起才會讀取一般的取代檔案。", "ゲームは {version} です。通常の差し替えファイルは {since} から読み込まれます。", "게임은 {version}입니다. 일반 교체 파일은 {since}부터 읽습니다.",
        "El juego es {version}. Lee archivos de reemplazo sueltos desde la {since}.", "Версия игры {version}. Обычные файлы замены она читает с {since}.", "O jogo é {version}. Ele lê arquivos comuns de substituição a partir da {since}.", "Το παιχνίδι είναι {version}. Διαβάζει απλά αρχεία αντικατάστασης από την {since}.",
        "Das Spiel ist {version}. Einfache Ersatzdateien liest es ab {since}.", "Le jeu est en {version}. Il lit les fichiers de remplacement simples à partir de {since}.", "Le jeu est en {version}. Il lit les fichiers de remplacement simples à partir de {since}.", "Gra ma wersję {version}. Zwykłe pliki zamienne odczytuje od {since}.", "Версія гри {version}. Звичайні файли заміни вона читає з {since}.";

    mod_json_too_big(max_mb: u64): "mod.json is larger than {max_mb} MB", "mod.json 大于 {max_mb} MB", "mod.json 大於 {max_mb} MB", "mod.json が {max_mb} MB を超えています", "mod.json이(가) {max_mb} MB보다 큽니다",
        "mod.json supera {max_mb} MB", "mod.json больше {max_mb} МБ", "mod.json é maior que {max_mb} MB", "το mod.json ξεπερνά τα {max_mb} MB",
        "mod.json ist größer als {max_mb} MB", "mod.json dépasse {max_mb} Mo", "mod.json dépasse {max_mb} Mo", "mod.json jest większy niż {max_mb} MB", "mod.json більший за {max_mb} МБ";
    zip_too_many_entries(max: usize): "the zip has more than {max} entries", "zip 中的条目超过 {max} 个", "zip 中的項目超過 {max} 個", "zip のエントリが {max} 件を超えています", "zip 항목이 {max}개를 넘습니다",
        "el zip tiene más de {max} entradas", "в zip больше {max} элементов", "o zip tem mais de {max} entradas", "το zip έχει πάνω από {max} καταχωρίσεις",
        "die zip hat mehr als {max} Einträge", "le zip contient plus de {max} entrées", "le zip contient plus de {max} entrées", "zip ma więcej niż {max} pozycji", "у zip понад {max} елементів";
    zip_entry_too_big(entry: &str, max_mb: u64): "{entry} is larger than {max_mb} MB", "{entry} 大于 {max_mb} MB", "{entry} 大於 {max_mb} MB", "{entry} が {max_mb} MB を超えています", "{entry}이(가) {max_mb} MB보다 큽니다",
        "{entry} supera {max_mb} MB", "{entry} больше {max_mb} МБ", "{entry} é maior que {max_mb} MB", "το {entry} ξεπερνά τα {max_mb} MB",
        "{entry} ist größer als {max_mb} MB", "{entry} dépasse {max_mb} Mo", "{entry} dépasse {max_mb} Mo", "{entry} jest większy niż {max_mb} MB", "{entry} більший за {max_mb} МБ";
    zip_not_a_file(entry: &str): "{entry} is not a regular file", "{entry} 不是普通文件", "{entry} 不是一般檔案", "{entry} は通常のファイルではありません", "{entry}은(는) 일반 파일이 아닙니다",
        "{entry} no es un archivo normal", "{entry} не является обычным файлом", "{entry} não é um arquivo comum", "το {entry} δεν είναι κανονικό αρχείο",
        "{entry} ist keine normale Datei", "{entry} n'est pas un fichier ordinaire", "{entry} n'est pas un fichier ordinaire", "{entry} nie jest zwykłym plikiem", "{entry} не є звичайним файлом";
    zip_translations_too_big(max_mb: u64): "the translations in it are together larger than {max_mb} MB", "其中的翻译文件合计大于 {max_mb} MB", "其中的翻譯檔合計大於 {max_mb} MB", "中の翻訳ファイルが合計で {max_mb} MB を超えています", "들어 있는 번역 파일이 모두 합쳐 {max_mb} MB보다 큽니다",
        "las traducciones que contiene superan juntas los {max_mb} MB", "переводы в нём вместе больше {max_mb} МБ", "as traduções nele somam mais de {max_mb} MB", "οι μεταφράσεις που περιέχει ξεπερνούν μαζί τα {max_mb} MB",
        "die Übersetzungen darin sind zusammen größer als {max_mb} MB", "les traductions qu'il contient dépassent ensemble {max_mb} Mo", "les traductions qu'il contient dépassent ensemble {max_mb} Mo", "tłumaczenia w nim mają razem ponad {max_mb} MB", "переклади в ньому разом більші за {max_mb} МБ";
    zip_same_translation(name: &str): "it holds more than one {name}. Unzip it and drop the one you want", "其中有多个 {name}。请解压后拖入你需要的那个", "其中有多個 {name}。請解壓縮後拖入你需要的那個", "{name} が複数入っています。展開して、使いたいファイルをドロップしてください", "{name}이(가) 여러 개 들어 있습니다. 압축을 풀고 원하는 파일을 끌어다 놓으세요",
        "contiene más de un {name}. Descomprímelo y arrastra el que quieras", "в нём несколько файлов {name}. Распакуйте его и перетащите нужный", "ele contém mais de um {name}. Descompacte-o e arraste o que você quer", "περιέχει περισσότερα από ένα {name}. Αποσυμπιέστε το και σύρετε αυτό που θέλετε",
        "sie enthält mehr als eine {name}. Entpacke sie und ziehe die gewünschte Datei auf dieses Fenster", "il contient plusieurs {name}. Décompressez-le et glissez celui que vous voulez", "il contient plusieurs {name}. Décompressez-le et glissez celui que vous voulez", "zawiera więcej niż jeden plik {name}. Rozpakuj go i upuść ten, który chcesz", "у ньому кілька файлів {name}. Розпакуйте його й перетягніть потрібний";

    // Errors. Their values arrive as text.
    not_added(name: &str, why: &str): "{name} was not added. {why}", "{name} 未添加。{why}", "{name} 未加入。{why}", "{name} は追加されませんでした。{why}", "{name}을(를) 추가하지 않았습니다. {why}",
        "{name} no se añadió. {why}", "{name} не добавлен. {why}", "{name} não foi adicionado. {why}", "Το {name} δεν προστέθηκε. {why}",
        "{name} wurde nicht hinzugefügt. {why}", "{name} n'a pas été ajouté. {why}", "{name} n'a pas été ajouté. {why}", "{name} nie został dodany. {why}", "{name} не додано. {why}";
    add_not_a_mod(why: &str): "It is not a mod: {why}.", "它不是模组：{why}。", "它不是模組：{why}。", "MODではありません：{why}。", "모드가 아닙니다: {why}.",
        "No es un mod: {why}.", "Это не мод: {why}.", "Não é um mod: {why}.", "Δεν είναι mod: {why}.",
        "Es ist kein Mod: {why}.", "Ce n'est pas un mod : {why}.", "Ce n'est pas un mod : {why}.", "To nie jest mod: {why}.", "Це не мод: {why}.";
    add_zip_unusable(why: &str): "The zip cannot be used: {why}.", "无法使用这个 zip：{why}。", "無法使用這個 zip：{why}。", "このzipは使えません：{why}。", "이 zip은 사용할 수 없습니다: {why}.",
        "No se puede usar el zip: {why}.", "Этот zip нельзя использовать: {why}.", "Não é possível usar o zip: {why}.", "Το zip δεν μπορεί να χρησιμοποιηθεί: {why}.",
        "Die zip kann nicht verwendet werden: {why}.", "Le zip ne peut pas être utilisé : {why}.", "Le zip ne peut pas être utilisé : {why}.", "Nie można użyć tego zipa: {why}.", "Цей zip не можна використати: {why}.";
    add_manifest_unusable(why: &str): "Its mod.json cannot be used: {why}.", "无法使用它的 mod.json：{why}。", "無法使用它的 mod.json：{why}。", "mod.json を使えません：{why}。", "mod.json을 사용할 수 없습니다: {why}.",
        "No se puede usar su mod.json: {why}.", "Его mod.json нельзя использовать: {why}.", "Não é possível usar o mod.json dele: {why}.", "Το mod.json του δεν μπορεί να χρησιμοποιηθεί: {why}.",
        "Seine mod.json kann nicht verwendet werden: {why}.", "Son mod.json ne peut pas être utilisé : {why}.", "Son mod.json ne peut pas être utilisé : {why}.", "Nie można użyć jego mod.json: {why}.", "Його mod.json не можна використати: {why}.";
    add_already_stored(version: &str): "Version {version} is already in the mods folder.", "版本 {version} 已在模组文件夹中。", "版本 {version} 已在模組資料夾中。", "バージョン {version} はすでにMODフォルダーにあります。", "버전 {version}은(는) 이미 모드 폴더에 있습니다.",
        "La versión {version} ya está en la carpeta de mods.", "Версия {version} уже есть в папке модов.", "A versão {version} já está na pasta de mods.", "Η έκδοση {version} υπάρχει ήδη στον φάκελο mods.",
        "Version {version} ist bereits im Mod-Ordner.", "La version {version} est déjà dans le dossier des mods.", "La version {version} est déjà dans le dossier des mods.", "Wersja {version} jest już w folderze modów.", "Версія {version} уже є в теці модів.";
    add_too_large(kb: u64): "It is too large (limit {kb} KB).", "它太大了（上限 {kb} KB）。", "它太大了（上限 {kb} KB）。", "大きすぎます（上限 {kb} KB）。", "너무 큽니다(한도 {kb} KB).",
        "Es demasiado grande (límite: {kb} KB).", "Он слишком большой (предел {kb} КБ).", "É grande demais (limite de {kb} KB).", "Είναι πολύ μεγάλο (όριο {kb} KB).",
        "Es ist zu groß (Grenze {kb} KB).", "Il est trop volumineux (limite : {kb} Ko).", "Il est trop volumineux (limite : {kb} Ko).", "Jest za duży (limit {kb} KB).", "Він завеликий (межа {kb} КБ).";
    add_unsafe_name(file: &str): "It holds a file with an unsafe name ({file}).", "其中有名称不安全的文件（{file}）。", "其中有名稱不安全的檔案（{file}）。", "安全でない名前のファイルが含まれています（{file}）。", "안전하지 않은 이름의 파일이 들어 있습니다({file}).",
        "Contiene un archivo con un nombre no seguro ({file}).", "Внутри есть файл с небезопасным именем ({file}).", "Contém um arquivo com nome inseguro ({file}).", "Περιέχει αρχείο με μη ασφαλές όνομα ({file}).",
        "Es enthält eine Datei mit unsicherem Namen ({file}).", "Il contient un fichier au nom dangereux ({file}).", "Il contient un fichier au nom dangereux ({file}).", "Zawiera plik o niebezpiecznej nazwie ({file}).", "Усередині є файл із небезпечною назвою ({file}).";
    err_json(path: String, why: String): "{path}: invalid JSON: {why}", "{path}：JSON 无效：{why}", "{path}：JSON 無效：{why}", "{path}：JSONが不正です：{why}", "{path}: 잘못된 JSON: {why}",
        "{path}: JSON no válido: {why}", "{path}: неверный JSON: {why}", "{path}: JSON inválido: {why}", "{path}: μη έγκυρο JSON: {why}",
        "{path}: ungültiges JSON: {why}", "{path} : JSON invalide : {why}", "{path} : JSON invalide : {why}", "{path}: nieprawidłowy JSON: {why}", "{path}: некоректний JSON: {why}";
    err_zip_limit(path: String, why: String): "{path}: {why}", "{path}：{why}", "{path}：{why}", "{path}：{why}", "{path}: {why}",
        "{path}: {why}", "{path}: {why}", "{path}: {why}", "{path}: {why}",
        "{path}: {why}", "{path} : {why}", "{path} : {why}", "{path}: {why}", "{path}: {why}";
    err_unsafe_path(path: String, name: String): "{path}: unsafe file name \"{name}\"", "{path}：不安全的文件名“{name}”", "{path}：不安全的名稱「{name}」", "{path}：安全でないファイル名 \"{name}\"", "{path}: 안전하지 않은 파일 이름 '{name}'",
        "{path}: nombre de archivo no seguro «{name}»", "{path}: небезопасное имя файла «{name}»", "{path}: nome de arquivo inseguro “{name}”", "{path}: μη ασφαλές όνομα αρχείου «{name}»",
        "{path}: unsicherer Dateiname „{name}“", "{path} : nom de fichier dangereux « {name} »", "{path} : nom de fichier dangereux « {name} »", "{path}: niebezpieczna nazwa pliku „{name}”", "{path}: небезпечна назва файлу «{name}»";
    err_zip(path: String, why: String): "{path}: not a readable zip: {why}", "{path}：无法读取的 zip：{why}", "{path}：無法讀取的 zip：{why}", "{path}：読み込めないzipです：{why}", "{path}: 읽을 수 없는 zip: {why}",
        "{path}: zip ilegible: {why}", "{path}: zip не читается: {why}", "{path}: zip ilegível: {why}", "{path}: μη αναγνώσιμο zip: {why}",
        "{path}: keine lesbare zip: {why}", "{path} : zip illisible : {why}", "{path} : zip illisible : {why}", "{path}: nie można odczytać zipa: {why}", "{path}: zip не читається: {why}";
    err_not_a_mod(path: String, why: String): "{path}: not a mod ({why})", "{path}：不是模组（{why}）", "{path}：不是模組（{why}）", "{path}：MODではありません（{why}）", "{path}: 모드가 아닙니다({why})",
        "{path}: no es un mod ({why})", "{path}: это не мод ({why})", "{path}: não é um mod ({why})", "{path}: δεν είναι mod ({why})",
        "{path}: kein Mod ({why})", "{path} : pas un mod ({why})", "{path} : pas un mod ({why})", "{path}: to nie mod ({why})", "{path}: це не мод ({why})";
    err_manifest(why: String): "invalid mod.json: {why}", "mod.json 无效：{why}", "mod.json 無效：{why}", "mod.json が不正です：{why}", "잘못된 mod.json: {why}",
        "mod.json no válido: {why}", "неверный mod.json: {why}", "mod.json inválido: {why}", "μη έγκυρο mod.json: {why}",
        "ungültige mod.json: {why}", "mod.json invalide : {why}", "mod.json invalide : {why}", "nieprawidłowy mod.json: {why}", "некоректний mod.json: {why}";
    err_future_version(file: String, found: String, supported: String): "{file} was written by a newer version of this tool (file version {found}, this tool understands up to {supported})", "{file} 由更新版本的本工具写入（文件版本 {found}，本工具最高支持 {supported}）", "{file} 由較新版本的本工具寫入（檔案版本 {found}，本工具最高支援 {supported}）", "{file} は新しいバージョンのこのツールで作成されています（ファイル版 {found}、対応は {supported} まで）", "{file}은(는) 이 도구의 최신 버전에서 작성되었습니다(파일 버전 {found}, 이 도구는 {supported}까지 지원)",
        "{file} fue escrito por una versión más nueva de esta herramienta (versión de archivo {found}; esta entiende hasta {supported})", "{file} записан более новой версией программы (версия файла {found}, эта понимает до {supported})", "{file} foi gravado por uma versão mais nova desta ferramenta (versão do arquivo {found}; esta entende até {supported})", "Το {file} γράφτηκε από νεότερη έκδοση του εργαλείου (έκδοση αρχείου {found}, αυτή διαβάζει έως {supported})",
        "{file} wurde von einer neueren Version dieses Werkzeugs geschrieben (Dateiversion {found}, diese versteht bis {supported})", "{file} a été écrit par une version plus récente de cet outil (version de fichier {found}, cet outil lit jusqu'à {supported})", "{file} a été écrit par une version plus récente de cet outil (version de fichier {found}, cet outil lit jusqu'à {supported})", "{file} zapisała nowsza wersja programu (wersja pliku {found}, ta obsługuje do {supported})", "{file} записано новішою версією програми (версія файлу {found}, ця розуміє до {supported})";
    err_bad_version(file: String): "{file}: missing or invalid \"version\" field", "{file}：缺少或无效的 \"version\" 字段", "{file}：缺少或無效的 \"version\" 欄位", "{file}：\"version\" フィールドがないか不正です", "{file}: \"version\" 필드가 없거나 잘못되었습니다",
        "{file}: campo \"version\" ausente o no válido", "{file}: поле \"version\" отсутствует или неверно", "{file}: campo \"version\" ausente ou inválido", "{file}: λείπει ή δεν είναι έγκυρο το πεδίο \"version\"",
        "{file}: Feld \"version\" fehlt oder ist ungültig", "{file} : champ \"version\" absent ou invalide", "{file} : champ \"version\" absent ou invalide", "{file}: brak pola \"version\" lub jest nieprawidłowe", "{file}: поле \"version\" відсутнє або некоректне";
    err_already_stored(id: String, version: String): "version {version} of the mod with id \"{id}\" is already in the store", "模组库中已有 id 为“{id}”的模组的 {version} 版本", "模組庫中已有 id 為「{id}」的模組的 {version} 版本", "id「{id}」のMODのバージョン {version} はすでにあります", "id '{id}'인 모드의 버전 {version}이(가) 이미 저장소에 있습니다",
        "ya está en el almacén la versión {version} del mod con id «{id}»", "версия {version} мода с id «{id}» уже есть в хранилище", "já existe no repositório a versão {version} do mod com id “{id}”", "υπάρχει ήδη στην αποθήκη η έκδοση {version} του mod με id «{id}»",
        "Version {version} des Mods mit id „{id}“ liegt schon im Speicher", "la version {version} du mod d'id « {id} » est déjà dans le dépôt", "la version {version} du mod d'id « {id} » est déjà dans le dépôt", "wersja {version} moda o id „{id}” jest już w magazynie", "версія {version} мода з id «{id}» вже є у сховищі";
    err_not_ours(path: String): "{path} is not ours (it does not match the store), so it was left alone", "{path} 不是本管理器的内容（与模组库不符），因此未做改动", "{path} 不是本管理器的內容（與模組庫不符），因此未做變更", "{path} は管理対象外（保管内容と一致しない）のため、そのままにしました", "{path}은(는) 이 매니저의 것이 아니어서(저장소와 일치하지 않음) 그대로 두었습니다",
        "{path} no es nuestro (no coincide con el almacén), así que no se tocó", "{path} не наш (не совпадает с хранилищем), поэтому не тронут", "{path} não é nosso (não corresponde ao repositório), então foi mantido", "Το {path} δεν είναι δικό μας (δεν ταιριάζει με την αποθήκη), οπότε δεν πειράχτηκε",
        "{path} gehört nicht uns (passt nicht zum Speicher) und blieb unangetastet", "{path} n'est pas à nous (ne correspond pas au dépôt) : il n'a pas été touché", "{path} n'est pas à nous (ne correspond pas au dépôt) : il n'a pas été touché", "{path} nie jest nasz (nie zgadza się z magazynem), więc go nie ruszono", "{path} не наш (не збігається зі сховищем), тому його не чіпали";
    err_link(kind: String, why: String): "link {kind} is not valid for this mod: {why}", "此模组无法使用 {kind} 链接：{why}", "此模組無法使用 {kind} 連結：{why}", "このMODには {kind} リンクを使えません：{why}", "이 모드에는 {kind} 링크를 사용할 수 없습니다: {why}",
        "el enlace {kind} no es válido para este mod: {why}", "ссылка типа {kind} не подходит для этого мода: {why}", "o link {kind} não é válido para este mod: {why}", "ο σύνδεσμος {kind} δεν ισχύει για αυτό το mod: {why}",
        "Link {kind} ist für diesen Mod ungültig: {why}", "le lien {kind} n'est pas valable pour ce mod : {why}", "le lien {kind} n'est pas valable pour ce mod : {why}", "dowiązanie {kind} jest nieprawidłowe dla tego moda: {why}", "посилання типу {kind} не підходить для цього мода: {why}";
    err_watch(path: String, why: String): "{path}: cannot watch for changes: {why}", "{path}：无法监视变更：{why}", "{path}：無法監看變更：{why}", "{path}：変更を監視できません：{why}", "{path}: 변경 사항을 감시할 수 없습니다: {why}",
        "{path}: no se pueden vigilar los cambios: {why}", "{path}: не удаётся отслеживать изменения: {why}", "{path}: não é possível monitorar alterações: {why}", "{path}: δεν είναι δυνατή η παρακολούθηση αλλαγών: {why}",
        "{path}: Änderungen können nicht überwacht werden: {why}", "{path} : impossible de surveiller les changements : {why}", "{path} : impossible de surveiller les changements : {why}", "{path}: nie można śledzić zmian: {why}", "{path}: не вдається стежити за змінами: {why}";
    err_changed_on_disk(path: String, file: String): "{path}: {file} changed since it was opened, so it was not saved", "{path}：{file} 在打开后已被更改，因此未保存", "{path}：{file} 在開啟後已被變更，因此未儲存", "{path}：{file} は開いた後に変更されたため、保存していません", "{path}: {file}이(가) 열린 뒤 변경되어 저장하지 않았습니다",
        "{path}: {file} cambió desde que se abrió, así que no se guardó", "{path}: {file} изменился после открытия, поэтому не сохранён", "{path}: {file} mudou desde que foi aberto, então não foi salvo", "{path}: το {file} άλλαξε αφότου ανοίχτηκε, οπότε δεν αποθηκεύτηκε",
        "{path}: {file} wurde seit dem Öffnen geändert und nicht gespeichert", "{path} : {file} a changé depuis son ouverture, il n'a pas été enregistré", "{path} : {file} a changé depuis son ouverture, il n'a pas été enregistré", "{path}: {file} zmienił się od otwarcia, więc nie zapisano", "{path}: {file} змінився після відкриття, тому не збережений";
    err_too_large(path: String, max: String): "{path}: larger than {max} bytes", "{path}：超过 {max} 字节", "{path}：超過 {max} 位元組", "{path}：{max} バイトを超えています", "{path}: {max}바이트를 초과합니다",
        "{path}: supera los {max} bytes", "{path}: больше {max} байт", "{path}: maior que {max} bytes", "{path}: ξεπερνά τα {max} byte",
        "{path}: größer als {max} Bytes", "{path} : plus de {max} octets", "{path} : plus de {max} octets", "{path}: większy niż {max} bajtów", "{path}: більший за {max} байтів";

    // Contact sheets.
    sheet_views_subtitle(n: usize): "{n} views around the model (360°)", "{n} 个环绕模型的视角（360°）", "{n} 個環繞模型的視角（360°）", "モデルを一周する {n} 視点（360°）", "모델 주위 {n}개 시점(360°)",
        "{n} vistas alrededor del modelo (360°)", "Виды вокруг модели: {n} (360°)", "{n} vistas ao redor do modelo (360°)", "{n} όψεις γύρω από το μοντέλο (360°)",
        "{n} Ansichten rund ums Modell (360°)", "{n} vues autour du modèle (360°)", "{n} vues autour du modèle (360°)", "Widoki wokół modelu: {n} (360°)", "Види навколо моделі: {n} (360°)";
    sheet_status_rendering(done: usize, total: usize): "Rendering view {done}/{total}", "正在渲染视图 {done}/{total}", "正在渲染檢視 {done}/{total}", "ビューを描画中 {done}/{total}", "시점 {done}/{total} 렌더링 중",
        "Renderizando vista {done}/{total}", "Отрисовка вида {done}/{total}", "Renderizando vista {done}/{total}", "Απόδοση όψης {done}/{total}",
        "Ansicht {done}/{total} wird gerendert", "Rendu de la vue {done}/{total}", "Rendu de la vue {done}/{total}", "Renderowanie widoku {done}/{total}", "Відмальовування виду {done}/{total}";
    sheet_exported(path: &dyn Display): "Contact sheet saved to {path}.", "联系表已保存到 {path}。", "聯絡表已儲存到 {path}。", "コンタクトシートを {path} に保存しました。", "콘택트 시트를 {path}에 저장했습니다.",
        "Hoja de contactos guardada en {path}.", "Контактный лист сохранён в {path}.", "Folha de contato salva em {path}.", "Το φύλλο επαφών αποθηκεύτηκε στο {path}.",
        "Kontaktbogen unter {path} gespeichert.", "Planche-contact enregistrée dans {path}.", "Planche-contact enregistrée dans {path}.", "Zapisano arkusz w {path}.", "Контактний аркуш збережено в {path}.";
    sheet_export_failed(why: &dyn Display): "The contact sheet could not be saved: {why}", "无法保存联系表：{why}", "無法儲存聯絡表：{why}", "コンタクトシートを保存できません：{why}", "콘택트 시트를 저장할 수 없습니다: {why}",
        "No se pudo guardar la hoja de contactos: {why}", "Не удалось сохранить контактный лист: {why}", "Não foi possível salvar a folha de contato: {why}", "Δεν αποθηκεύτηκε το φύλλο επαφών: {why}",
        "Der Kontaktbogen konnte nicht gespeichert werden: {why}", "Impossible d'enregistrer la planche-contact : {why}", "Impossible d'enregistrer la planche-contact : {why}", "Nie udało się zapisać arkusza: {why}", "Не вдалося зберегти контактний аркуш: {why}";
    sheet_export_name(pilot: &str): "{pilot} contact sheet.jpg", "{pilot} 联系表.jpg", "{pilot} 聯絡表.jpg", "{pilot} コンタクトシート.jpg", "{pilot} 콘택트 시트.jpg",
        "{pilot} hoja de contactos.jpg", "{pilot} контактный лист.jpg", "{pilot} folha de contato.jpg", "{pilot} φύλλο επαφών.jpg",
        "{pilot} Kontaktbogen.jpg", "{pilot} planche-contact.jpg", "{pilot} planche-contact.jpg", "{pilot} arkusz.jpg", "{pilot} контактний аркуш.jpg";
    sheet_preview_failed(why: String): "The finished sheet could not be shown: {why}", "无法显示已完成的联系表：{why}", "無法顯示已完成的聯絡表：{why}", "完成したシートを表示できません：{why}", "완성된 시트를 표시할 수 없습니다: {why}",
        "No se pudo mostrar la hoja terminada: {why}", "Не удалось показать готовый лист: {why}", "Não foi possível mostrar a folha pronta: {why}", "Δεν εμφανίστηκε το έτοιμο φύλλο: {why}",
        "Der fertige Bogen konnte nicht angezeigt werden: {why}", "Impossible d'afficher la planche terminée : {why}", "Impossible d'afficher la planche terminée : {why}", "Nie można wyświetlić gotowego arkusza: {why}", "Не вдалося показати готовий аркуш: {why}";
    standard_value(value: &str): "standard {value}", "标准：{value}", "標準：{value}", "標準：{value}", "표준: {value}",
        "estándar {value}", "стандарт: {value}", "padrão {value}", "τυπικό {value}",
        "Standard {value}", "standard {value}", "standard {value}", "standard {value}", "стандарт: {value}";
    machine_range(min: f64, max: f64): "{min} to {max}. The game uses the nearest value in range.", "范围 {min} 到 {max}。超出时游戏使用最接近的值。", "範圍 {min} 到 {max}。超出時遊戲使用最接近的值。", "範囲 {min}～{max}。範囲外は最も近い値になります。", "{min}에서 {max}까지. 범위를 벗어나면 가장 가까운 값을 사용합니다.",
        "{min} a {max}. El juego usa el valor más cercano dentro del rango.", "От {min} до {max}. Игра берёт ближайшее значение в этих пределах.", "{min} a {max}. O jogo usa o valor mais próximo na faixa.", "{min} έως {max}. Το παιχνίδι χρησιμοποιεί την πλησιέστερη τιμή εντός ορίων.",
        "{min} bis {max}. Das Spiel nutzt den nächsten Wert im Bereich.", "De {min} à {max}. Le jeu utilise la valeur la plus proche dans la plage.", "De {min} à {max}. Le jeu utilise la valeur la plus proche dans la plage.", "Od {min} do {max}. Gra użyje najbliższej wartości z zakresu.", "Від {min} до {max}. Гра бере найближче значення в цих межах.";
    fcs_missing(name: &str): "No file has a profile named {name}, so the game uses standard.", "没有文件包含名为 {name} 的配置，游戏将使用 standard。", "沒有檔案包含名為 {name} 的設定檔，遊戲將使用 standard。", "{name} というプロファイルはどのファイルにもないため、ゲームは standard を使います。", "{name} 프로필이 있는 파일이 없어 게임은 standard를 씁니다.",
        "Ningún archivo tiene un perfil llamado {name}, así que el juego usa standard.", "Ни в одном файле нет профиля {name}, поэтому игра использует standard.", "Nenhum arquivo tem um perfil chamado {name}, então o jogo usa standard.", "Κανένα αρχείο δεν έχει προφίλ με όνομα {name}, οπότε το παιχνίδι χρησιμοποιεί το standard.",
        "Keine Datei hat ein Profil namens {name}, daher nutzt das Spiel standard.", "Aucun fichier n'a de profil nommé {name}, le jeu utilise donc standard.", "Aucun fichier n'a de profil nommé {name}, le jeu utilise donc standard.", "Żaden plik nie ma profilu {name}, więc gra użyje standard.", "Жоден файл не має профілю {name}, тому гра використовує standard.";
    // Export.
    export_written(size: &str): "{size} written to", "已将 {size} 写入", "已將 {size} 寫入", "{size} を書き出しました：", "{size} 저장 위치:",
        "{size} guardados en", "{size} записано в", "{size} gravados em", "Γράφτηκαν {size} στο",
        "{size} geschrieben nach", "{size} enregistrés dans", "{size} enregistrés dans", "Zapisano {size} do", "{size} записано до";
    export_progress(section: &str, done: &str, total: &str): "{section} · {done} of {total}", "{section} · {done} / {total}", "{section} · {done} / {total}", "{section} · {done} / {total}", "{section} · {done} / {total}",
        "{section} · {done} de {total}", "{section} · {done} из {total}", "{section} · {done} de {total}", "{section} · {done} από {total}",
        "{section} · {done} von {total}", "{section} · {done} sur {total}", "{section} · {done} sur {total}", "{section} · {done} z {total}", "{section} · {done} з {total}";
    export_folder_away(path: &dyn Display): "Could not export: the folder {path} can't be reached.", "无法导出：无法访问文件夹 {path}。", "無法匯出：無法存取資料夾 {path}。", "書き出せません：フォルダー {path} にアクセスできません。", "내보낼 수 없습니다: {path} 폴더에 접근할 수 없습니다.",
        "No se pudo exportar: no se puede acceder a la carpeta {path}.", "Не удалось экспортировать: папка {path} недоступна.", "Não foi possível exportar: a pasta {path} não está acessível.", "Αδύνατη η εξαγωγή: ο φάκελος {path} δεν είναι προσβάσιμος.",
        "Export nicht möglich: Der Ordner {path} ist nicht erreichbar.", "Exportation impossible : le dossier {path} est inaccessible.", "Exportation impossible : le dossier {path} est inaccessible.", "Nie można wyeksportować: folder {path} jest niedostępny.", "Не вдалося експортувати: тека {path} недоступна.";
    export_over_own(path: &dyn Display): "{path} is in one of the manager's own folders or files. Save the export somewhere else.", "{path} 位于管理器自己的文件夹或文件中。请将导出保存到其他位置。", "{path} 位於管理器自己的資料夾或檔案中。請將匯出檔儲存到其他位置。", "{path} はマネージャーが使うフォルダーまたはファイルです。別の場所に保存してください。", "{path}은(는) 매니저가 사용하는 폴더 또는 파일에 있습니다. 다른 곳에 저장하세요.",
        "{path} está en una carpeta o archivo del propio gestor. Guarda la exportación en otro sitio.", "{path} находится в собственных папках или файлах менеджера. Сохраните экспорт в другое место.", "{path} está em uma pasta ou arquivo do próprio gerenciador. Salve a exportação em outro lugar.", "Το {path} βρίσκεται σε φάκελο ή αρχείο του ίδιου του διαχειριστή. Αποθηκεύστε την εξαγωγή αλλού.",
        "{path} liegt in einem Ordner oder einer Datei des Managers. Speichere den Export woanders.", "{path} fait partie des dossiers ou fichiers du gestionnaire. Enregistrez l'export ailleurs.", "{path} fait partie des dossiers ou fichiers du gestionnaire. Enregistrez l'export ailleurs.", "{path} należy do folderów lub plików menedżera. Zapisz eksport gdzie indziej.", "{path} належить до власних тек або файлів менеджера. Збережіть експорт деінде.";
    export_file_changed(path: &dyn Display): "{path} changed while it was being exported. Try again.", "导出时 {path} 发生了变化。请重试。", "匯出時 {path} 發生了變更。請再試一次。", "書き出し中に {path} が変更されました。もう一度お試しください。", "내보내는 동안 {path}이(가) 변경되었습니다. 다시 시도하세요.",
        "{path} cambió mientras se exportaba. Inténtalo de nuevo.", "{path} изменился во время экспорта. Повторите попытку.", "{path} mudou durante a exportação. Tente novamente.", "Το {path} άλλαξε κατά την εξαγωγή. Δοκιμάστε ξανά.",
        "{path} hat sich während des Exports geändert. Versuche es erneut.", "{path} a changé pendant l'exportation. Réessayez.", "{path} a changé pendant l'exportation. Réessayez.", "Plik {path} zmienił się podczas eksportu. Spróbuj ponownie.", "{path} змінився під час експорту. Спробуйте ще раз.";
    export_too_many(max: usize): "Could not export: there are more than {max} files.", "无法导出：文件超过 {max} 个。", "無法匯出：檔案超過 {max} 個。", "書き出せません：ファイルが {max} 個を超えています。", "내보낼 수 없습니다: 파일이 {max}개를 넘습니다.",
        "No se pudo exportar: hay más de {max} archivos.", "Не удалось экспортировать: файлов больше {max}.", "Não foi possível exportar: há mais de {max} arquivos.", "Αδύνατη η εξαγωγή: υπάρχουν περισσότερα από {max} αρχεία.",
        "Export nicht möglich: Es sind mehr als {max} Dateien.", "Exportation impossible : il y a plus de {max} fichiers.", "Exportation impossible : il y a plus de {max} fichiers.", "Nie można wyeksportować: plików jest więcej niż {max}.", "Не вдалося експортувати: файлів більше ніж {max}.";
    // Script mods in the game.
    script_mod_gone(id: &str): "The mod with code {id} is on, but it is no longer in the library.", "含代码的模组 {id} 已启用，但已不在库中。", "含程式碼的模組 {id} 已啟用，但已不在模組庫中。", "コード入りMOD {id} はオンですが、ライブラリにありません。", "코드 포함 모드 {id}이(가) 켜져 있지만 라이브러리에 없습니다.", "El mod con código {id} está activado, pero ya no está en la biblioteca.", "Мод с кодом {id} включён, но его больше нет в библиотеке.", "O mod com código {id} está ativado, mas não está mais na biblioteca.", "Το mod με κώδικα {id} είναι ενεργό, αλλά δεν υπάρχει πια στη βιβλιοθήκη.", "Der Mod mit Code {id} ist an, aber nicht mehr in der Bibliothek.", "Le mod avec code {id} est activé, mais n'est plus dans la bibliothèque.", "Le mod avec code {id} est activé, mais n'est plus dans la bibliothèque.", "Mod z kodem {id} jest włączony, ale nie ma go już w bibliotece.", "Мод з кодом {id} увімкнено, але його вже немає в бібліотеці.";
    script_mod_blocked(name: &str, path: &dyn Display): "{name} is not in the game, because {path} is already there and the manager did not put it there. Move it away, then launch again.", "{name} 未放入游戏，因为 {path} 已存在，且不是由管理器放置的。请将其移走，然后重新启动游戏。", "{name} 未放入遊戲，因為 {path} 已存在，且不是由管理器放置的。請將其移走，然後重新啟動遊戲。", "{path} が既にあり、マネージャーが置いたものではないため、{name} はゲームに入っていません。それを別の場所に移してから、もう一度起動してください。", "{path}이(가) 이미 있고 매니저가 넣은 것이 아니어서 {name}을(를) 게임에 넣지 않았습니다. 그것을 옮긴 뒤 다시 실행하세요.", "{name} no está en el juego, porque {path} ya existe y no lo puso el gestor. Muévelo a otro lugar y vuelve a iniciar el juego.", "{name} не добавлен в игру: {path} уже существует, и его создал не менеджер. Уберите его и запустите игру снова.", "{name} não está no jogo, porque {path} já existe e não foi colocado pelo gerenciador. Mova-o para outro lugar e inicie de novo.", "Το {name} δεν είναι στο παιχνίδι, γιατί το {path} υπάρχει ήδη και δεν το έβαλε ο διαχειριστής. Μετακίνησέ το και ξεκίνα ξανά.", "{name} ist nicht im Spiel, weil {path} schon da ist und nicht vom Manager stammt. Verschiebe es und starte das Spiel erneut.", "{name} n'est pas dans le jeu, car {path} existe déjà et n'a pas été placé par le gestionnaire. Déplacez-le, puis relancez le jeu.", "{name} n'est pas dans le jeu, car {path} existe déjà et n'a pas été placé par le gestionnaire. Déplacez-le, puis relancez le jeu.", "{name} nie jest w grze, bo {path} już istnieje i nie umieścił go tam menedżer. Przenieś to w inne miejsce i uruchom grę ponownie.", "{name} не додано до гри: {path} вже існує, і його створив не менеджер. Перемістіть його та запустіть гру знову.";
    overrides_bad_line(line: usize): "None of your overrides is in the game, because the manager can't read line {line} of your overrides file.", "你的覆盖设置均未放入游戏，因为管理器无法读取覆盖设置文件的第 {line} 行。", "你的覆寫設定均未放入遊戲，因為管理器無法讀取覆寫設定檔的第 {line} 行。", "上書き設定ファイルの {line} 行目を読み取れないため、自分の上書き設定はゲームに入っていません。", "내 덮어쓰기 파일의 {line}번째 줄을 읽을 수 없어 덮어쓰기를 게임에 넣지 않았습니다.", "Ninguno de tus ajustes propios está en el juego, porque el gestor no puede leer la línea {line} de su archivo.", "Ваши переопределения не добавлены в игру: менеджер не может прочитать строку {line} их файла.", "Nenhuma das suas substituições está no jogo, porque o gerenciador não consegue ler a linha {line} do arquivo delas.", "Καμία παράκαμψή σου δεν είναι στο παιχνίδι, γιατί ο διαχειριστής δεν μπορεί να διαβάσει τη γραμμή {line} του αρχείου τους.", "Keine deiner Überschreibungen ist im Spiel, weil der Manager Zeile {line} ihrer Datei nicht lesen kann.", "Aucun de vos remplacements n'est dans le jeu, car le gestionnaire ne peut pas lire la ligne {line} de leur fichier.", "Aucun de vos remplacements n'est dans le jeu, car le gestionnaire ne peut pas lire la ligne {line} de leur fichier.", "Żadnego z twoich nadpisań nie ma w grze, bo menedżer nie może odczytać wiersza {line} ich pliku.", "Ваші перевизначення не додано до гри: менеджер не може прочитати рядок {line} їхнього файлу.";
    overrides_unread(why: &str): "None of your overrides is in the game, because your overrides file could not be read: {why}", "你的覆盖设置均未放入游戏，因为无法读取覆盖设置文件：{why}", "你的覆寫設定均未放入遊戲，因為無法讀取覆寫設定檔：{why}", "上書き設定ファイルを読み取れなかったため、自分の上書き設定はゲームに入っていません：{why}", "내 덮어쓰기 파일을 읽을 수 없어 덮어쓰기를 게임에 넣지 않았습니다: {why}", "Ninguno de tus ajustes propios está en el juego, porque no se pudo leer su archivo: {why}", "Ваши переопределения не добавлены в игру: не удалось прочитать их файл: {why}", "Nenhuma das suas substituições está no jogo, porque não foi possível ler o arquivo delas: {why}", "Καμία παράκαμψή σου δεν είναι στο παιχνίδι, γιατί δεν ήταν δυνατή η ανάγνωση του αρχείου τους: {why}", "Keine deiner Überschreibungen ist im Spiel, weil ihre Datei nicht gelesen werden konnte: {why}", "Aucun de vos remplacements n'est dans le jeu, car leur fichier n'a pas pu être lu : {why}", "Aucun de vos remplacements n'est dans le jeu, car leur fichier n'a pas pu être lu : {why}", "Żadnego z twoich nadpisań nie ma w grze, bo nie udało się odczytać ich pliku: {why}", "Ваші перевизначення не додано до гри: не вдалося прочитати їхній файл: {why}";
    overrides_left_out(settings: &str): "Left out of your overrides, because the game sets these itself: {settings}", "以下设置由游戏自行决定，已从你的覆盖设置中略去：{settings}", "以下設定由遊戲自行決定，已從你的覆寫設定中略去：{settings}", "次の設定はゲーム自身が決めるため、上書き設定から除外しました：{settings}", "다음 설정은 게임이 직접 정하므로 내 덮어쓰기에서 제외했습니다: {settings}", "Se omitieron de tus ajustes propios, porque los define el propio juego: {settings}", "Пропущено в ваших переопределениях, так как это задаёт сама игра: {settings}", "Deixadas fora das suas substituições, porque o próprio jogo as define: {settings}", "Παραλείφθηκαν από τις παρακάμψεις σου, γιατί τις ορίζει το ίδιο το παιχνίδι: {settings}", "Aus deinen Überschreibungen ausgelassen, weil das Spiel sie selbst festlegt: {settings}", "Exclus de vos remplacements, car le jeu les définit lui-même : {settings}", "Exclus de vos remplacements, car le jeu les définit lui-même : {settings}", "Pominięto w twoich nadpisaniach, bo gra ustawia to sama: {settings}", "Пропущено у ваших перевизначеннях, бо це задає сама гра: {settings}";
    script_mods_bad_line(line: usize): "No mod with code is in the game, because the manager can't read line {line} of your override.cfg.", "没有含代码的模组放入游戏，因为管理器无法读取 override.cfg 的第 {line} 行。", "沒有含程式碼的模組放入遊戲，因為管理器無法讀取 override.cfg 的第 {line} 行。", "override.cfg の {line} 行目を読み取れないため、コード入りMODはゲームに入っていません。", "override.cfg의 {line}번째 줄을 읽을 수 없어 코드 포함 모드를 게임에 넣지 않았습니다.", "No hay ningún mod con código en el juego, porque el gestor no puede leer la línea {line} de tu override.cfg.", "Моды с кодом не добавлены в игру: менеджер не может прочитать строку {line} вашего override.cfg.", "Nenhum mod com código está no jogo, porque o gerenciador não consegue ler a linha {line} do seu override.cfg.", "Κανένα mod με κώδικα δεν είναι στο παιχνίδι, γιατί ο διαχειριστής δεν μπορεί να διαβάσει τη γραμμή {line} του override.cfg σου.", "Kein Mod mit Code ist im Spiel, weil der Manager Zeile {line} deiner override.cfg nicht lesen kann.", "Aucun mod avec code n'est dans le jeu, car le gestionnaire ne peut pas lire la ligne {line} de votre override.cfg.", "Aucun mod avec code n'est dans le jeu, car le gestionnaire ne peut pas lire la ligne {line} de votre override.cfg.", "Żaden mod z kodem nie jest w grze, bo menedżer nie może odczytać wiersza {line} pliku override.cfg.", "Моди з кодом не додано до гри: менеджер не може прочитати рядок {line} вашого override.cfg.";
    // Import.
    import_damaged(file: &str): "{file}: this export is damaged.", "{file}：此导出文件已损坏。", "{file}：此匯出檔已損毀。", "{file}：このファイルは破損しています。", "{file}: 이 파일은 손상되었습니다.", "{file}: esta exportación está dañada.", "{file}: этот экспорт повреждён.", "{file}: esta exportação está danificada.", "{file}: αυτή η εξαγωγή είναι κατεστραμμένη.", "{file}: Dieser Export ist beschädigt.", "{file} : cet export est endommagé.", "{file} : cet export est endommagé.", "{file}: ten eksport jest uszkodzony.", "{file}: цей експорт пошкоджено.";
    import_unsafe(name: &str): "The export holds a file the manager will not write: {name}", "导出文件中包含管理器不会写入的文件：{name}", "匯出檔含有管理器不會寫入的檔案：{name}", "マネージャーが書き込まないファイルが含まれています：{name}", "매니저가 쓰지 않는 파일이 들어 있습니다: {name}", "La exportación contiene un archivo que el gestor no escribirá: {name}", "В экспорте есть файл, который менеджер не будет записывать: {name}", "A exportação contém um arquivo que o gerenciador não grava: {name}", "Η εξαγωγή περιέχει αρχείο που ο διαχειριστής δεν θα γράψει: {name}", "Der Export enthält eine Datei, die der Manager nicht schreibt: {name}", "L'export contient un fichier que le gestionnaire n'écrira pas : {name}", "L'export contient un fichier que le gestionnaire n'écrira pas : {name}", "Eksport zawiera plik, którego menedżer nie zapisze: {name}", "Експорт містить файл, який менеджер не записуватиме: {name}";
    import_folder_away(path: &dyn Display): "The folder {path} can't be reached.", "无法访问文件夹 {path}。", "無法存取資料夾 {path}。", "フォルダー {path} にアクセスできません。", "{path} 폴더에 접근할 수 없습니다.", "No se puede acceder a la carpeta {path}.", "Папка {path} недоступна.", "A pasta {path} não está acessível.", "Ο φάκελος {path} δεν είναι προσβάσιμος.", "Der Ordner {path} ist nicht erreichbar.", "Le dossier {path} est inaccessible.", "Le dossier {path} est inaccessible.", "Folder {path} jest niedostępny.", "Тека {path} недоступна.";
    import_no_space(need: &str, drive: &str, free: &str): "Importing needs {need} free on {drive}. There is {free}.", "导入需要 {drive} 有 {need} 可用空间。当前只有 {free}。", "匯入需要 {drive} 有 {need} 可用空間。目前只有 {free}。", "読み込みには {drive} に {need} の空きが必要です。空きは {free} です。", "가져오려면 {drive}에 {need}의 여유 공간이 필요합니다. 현재 {free}입니다.", "Para importar se necesitan {need} libres en {drive}. Hay {free}.", "Для импорта нужно {need} свободного места на {drive}. Свободно {free}.", "Importar precisa de {need} livres em {drive}. Há {free}.", "Η εισαγωγή χρειάζεται {need} ελεύθερα στο {drive}. Υπάρχουν {free}.", "Der Import braucht {need} freien Speicher auf {drive}. Frei sind {free}.", "L'importation demande {need} libres sur {drive}. Il y a {free}.", "L'importation demande {need} libres sur {drive}. Il y a {free}.", "Import wymaga {need} wolnego miejsca na {drive}. Jest {free}.", "Для імпорту потрібно {need} вільного місця на {drive}. Вільно {free}.";
    import_refused(why: &str): "{why} Nothing was changed.", "{why} 未做任何更改。", "{why} 未做任何變更。", "{why} 何も変更していません。", "{why} 아무것도 바뀌지 않았습니다.", "{why} No se cambió nada.", "{why} Ничего не изменено.", "{why} Nada foi alterado.", "{why} Δεν άλλαξε τίποτα.", "{why} Nichts wurde geändert.", "{why} Rien n'a été modifié.", "{why} Rien n'a été modifié.", "{why} Nic nie zmieniono.", "{why} Нічого не змінено.";
    // Adding and managing mods with code.
    code_found_in(file: &str): "It has no override.cfg. This line was found in {file}. Check that it is right.", "它没有 override.cfg。此行是在 {file} 中找到的。请确认它正确。", "它沒有 override.cfg。此行是在 {file} 中找到的。請確認它正確。", "override.cfg がありません。この行は {file} で見つかりました。正しいか確認してください。", "override.cfg가 없습니다. 이 줄은 {file}에서 찾았습니다. 맞는지 확인하세요.", "No tiene override.cfg. Esta línea se encontró en {file}. Comprueba que sea correcta.", "В нём нет override.cfg. Эта строка найдена в {file}. Проверьте, что она верна.", "Ele não tem override.cfg. Esta linha foi encontrada em {file}. Confira se está certa.", "Δεν έχει override.cfg. Αυτή η γραμμή βρέθηκε στο {file}. Ελέγξτε ότι είναι σωστή.", "Es hat keine override.cfg. Diese Zeile stand in {file}. Prüfe, ob sie stimmt.", "Il n'a pas d'override.cfg. Cette ligne a été trouvée dans {file}. Vérifiez qu'elle est correcte.", "Il n'a pas d'override.cfg. Cette ligne a été trouvée dans {file}. Vérifiez qu'elle est correcte.", "Nie ma pliku override.cfg. Ten wiersz znaleziono w {file}. Sprawdź, czy jest poprawny.", "У ньому немає override.cfg. Цей рядок знайдено у {file}. Перевірте, що він правильний.";
    code_update_title(name: &str, version: &str): "Update {name} to {version}?", "将 {name} 更新到 {version}？", "要將 {name} 更新到 {version} 嗎？", "{name} を {version} に更新しますか？", "{name}을(를) {version}(으)로 업데이트할까요?", "¿Actualizar {name} a {version}?", "Обновить {name} до {version}?", "Atualizar {name} para {version}?", "Να ενημερωθεί το {name} σε {version};", "{name} auf {version} aktualisieren?", "Mettre à jour {name} vers {version} ?", "Mettre à jour {name} vers {version}?", "Zaktualizować {name} do {version}?", "Оновити {name} до {version}?";
    code_update_body(new: &str, old: &str): "{new} is added beside {old} and used instead. You can switch back or delete either one.", "{new} 会与 {old} 并存并取而代之使用。你可以切换回去或删除任意一个。", "{new} 會與 {old} 並存並取而代之使用。你可以切換回去或刪除任一個。", "{new} は {old} と並べて追加され、代わりに使われます。元に戻すことも、どちらかを削除することもできます。", "{new}이(가) {old} 옆에 추가되어 대신 사용됩니다. 되돌리거나 어느 쪽이든 삭제할 수 있습니다.", "{new} se añade junto a {old} y se usa en su lugar. Puedes volver atrás o eliminar cualquiera.", "{new} добавляется рядом с {old} и используется вместо неё. Можно вернуться или удалить любую из них.", "{new} é adicionada ao lado de {old} e passa a ser usada. Você pode voltar ou excluir qualquer uma.", "Η {new} προστίθεται δίπλα στην {old} και χρησιμοποιείται αντί για αυτήν. Μπορείτε να γυρίσετε πίσω ή να διαγράψετε όποια θέλετε.", "{new} wird neben {old} hinzugefügt und stattdessen verwendet. Du kannst zurückwechseln oder eine der beiden löschen.", "La {new} est ajoutée à côté de la {old} et utilisée à sa place. Vous pouvez revenir en arrière ou supprimer l'une ou l'autre.", "La {new} est ajoutée à côté de la {old} et utilisée à sa place. Vous pouvez revenir en arrière ou supprimer l'une ou l'autre.", "{new} zostanie dodana obok {old} i będzie używana zamiast niej. Możesz wrócić albo usunąć dowolną z nich.", "{new} додається поруч із {old} і використовується замість неї. Можна повернутися або видалити будь-яку з них.";
    code_weak_match(name: &str): "It uses the same loader as {name}. Choose Update only if it is a newer version of {name}.", "它与 {name} 使用同一个加载器。仅当它是 {name} 的新版本时才选择更新。", "它與 {name} 使用相同的載入器。僅當它是 {name} 的新版本時才選擇更新。", "{name} と同じローダーを使っています。{name} の新しいバージョンである場合にのみ「更新」を選んでください。", "{name}과(와) 같은 로더를 사용합니다. {name}의 새 버전일 때만 업데이트를 선택하세요.", "Usa el mismo cargador que {name}. Elige Actualizar solo si es una versión más nueva de {name}.", "Использует тот же загрузчик, что и {name}. Выбирайте «Обновить», только если это новая версия {name}.", "Usa o mesmo carregador que {name}. Escolha Atualizar somente se for uma versão mais nova de {name}.", "Χρησιμοποιεί τον ίδιο loader με το {name}. Επιλέξτε Ενημέρωση μόνο αν είναι νεότερη έκδοση του {name}.", "Er nutzt denselben Loader wie {name}. Wähle Aktualisieren nur, wenn es eine neuere Version von {name} ist.", "Il utilise le même chargeur que {name}. Choisissez Mettre à jour seulement s'il s'agit d'une version plus récente de {name}.", "Il utilise le même chargeur que {name}. Choisissez Mettre à jour seulement s'il s'agit d'une version plus récente de {name}.", "Używa tego samego programu ładującego co {name}. Wybierz Zaktualizuj tylko, jeśli to nowsza wersja {name}.", "Використовує той самий завантажувач, що й {name}. Обирайте «Оновити», лише якщо це новіша версія {name}.";
    code_bundled(n: usize): "Mods for your mods list: {n}", "加入模组列表的模组：{n}", "加入模組清單的模組：{n}", "MODリストに追加するMOD：{n}", "모드 목록에 추가되는 모드: {n}", "Mods para tu lista: {n}", "Модов в ваш список: {n}", "Mods para sua lista: {n}", "Mod για τη λίστα σας: {n}", "Mods für deine Modliste: {n}", "Mods pour votre liste : {n}", "Mods pour votre liste : {n}", "Mody na Twoją listę: {n}", "Модів у ваш список: {n}";
    code_files(n: usize): "Files you or the mod added: {n}", "你或模组添加的文件：{n}", "你或模組新增的檔案：{n}", "あなたやMODが追加したファイル：{n}", "직접 또는 모드가 추가한 파일: {n}", "Archivos que añadisteis tú o el mod: {n}", "Файлов, добавленных вами или модом: {n}", "Arquivos que você ou o mod adicionaram: {n}", "Αρχεία που προσθέσατε εσείς ή το mod: {n}", "Von dir oder dem Mod hinzugefügte Dateien: {n}", "Fichiers ajoutés par vous ou le mod : {n}", "Fichiers ajoutés par vous ou le mod : {n}", "Pliki dodane przez Ciebie lub moda: {n}", "Файлів, доданих вами або модом: {n}";
    findings_more(n: usize): "and {n} more", "另有 {n} 项", "另有 {n} 項", "ほか {n} 件", "외 {n}개", "y {n} más", "и ещё {n}", "e mais {n}", "και {n} ακόμη", "und {n} weitere", "et {n} de plus", "et {n} de plus", "i jeszcze {n}", "і ще {n}";
    code_delete_added(n: usize, size: &str): "This also deletes added files: {n} ({size}).", "同时删除新增的文件：{n} 个（{size}）。", "同時刪除新增的檔案：{n} 個（{size}）。", "追加されたファイル {n} 件（{size}）も削除されます。", "추가된 파일 {n}개({size})도 함께 삭제됩니다.", "También se eliminan los archivos añadidos: {n} ({size}).", "Также будут удалены добавленные файлы: {n} ({size}).", "Os arquivos adicionados também são excluídos: {n} ({size}).", "Διαγράφονται και τα αρχεία που προστέθηκαν: {n} ({size}).", "Hinzugefügte Dateien werden mitgelöscht: {n} ({size}).", "Les fichiers ajoutés sont aussi supprimés : {n} ({size}).", "Les fichiers ajoutés sont aussi supprimés : {n} ({size}).", "Usunięte zostaną też dodane pliki: {n} ({size}).", "Також буде видалено додані файли: {n} ({size}).";
    code_clashes_title(n: usize): "Clashes between mods with code: {n}", "含代码的模组之间的冲突：{n}", "含程式碼的模組之間的衝突：{n}", "コード入りMOD間の競合：{n}", "코드 포함 모드 간의 충돌: {n}", "Choques entre mods con código: {n}", "Конфликты между модами с кодом: {n}", "Conflitos entre mods com código: {n}", "Συγκρούσεις μεταξύ mod με κώδικα: {n}", "Konflikte zwischen Mods mit Code: {n}", "Conflits entre mods avec code : {n}", "Conflits entre mods avec code : {n}", "Konflikty między modami z kodem: {n}", "Конфлікти між модами з кодом: {n}";
    code_changed_title(name: &str): "The files of {name} have changed", "{name} 的文件已更改", "{name} 的檔案已變更", "{name} のファイルが変更されています", "{name}의 파일이 변경되었습니다", "Los archivos de {name} han cambiado", "Файлы {name} изменились", "Os arquivos de {name} mudaram", "Τα αρχεία του {name} άλλαξαν", "Die Dateien von {name} wurden geändert", "Les fichiers de {name} ont changé", "Les fichiers de {name} ont changé", "Pliki {name} się zmieniły", "Файли {name} змінилися";
    code_turn_on_title(name: &str): "Turn on {name}?", "开启 {name}？", "開啟 {name}？", "{name} をオンにしますか？", "{name}을(를) 켤까요?", "¿Activar {name}?", "Включить {name}?", "Ativar {name}?", "Ενεργοποίηση του {name};", "{name} einschalten?", "Activer {name} ?", "Activer {name} ?", "Włączyć {name}?", "Увімкнути {name}?";
    code_added(name: &str): "Added {name}. Tick it to turn it on.", "已添加 {name}。勾选即可开启。", "已新增 {name}。勾選即可開啟。", "{name} を追加しました。チェックを入れるとオンになります。", "{name}을(를) 추가했습니다. 체크하면 켜집니다.", "Se añadió {name}. Márcalo para activarlo.", "Мод {name} добавлен. Отметьте его, чтобы включить.", "{name} adicionado. Marque para ativar.", "Το {name} προστέθηκε. Τσεκάρετέ το για να ενεργοποιηθεί.", "{name} hinzugefügt. Zum Einschalten ankreuzen.", "{name} ajouté. Cochez-le pour l'activer.", "{name} ajouté. Cochez-le pour l'activer.", "Dodano {name}. Zaznacz, aby włączyć.", "{name} додано. Позначте, щоб увімкнути.";
    code_updated(name: &str, version: &str): "{name} is now {version}.", "{name} 现在是 {version}。", "{name} 現在是 {version}。", "{name} は {version} になりました。", "{name}은(는) 이제 {version}입니다.", "{name} ahora es {version}.", "{name}: теперь версия {version}.", "{name} agora é {version}.", "Το {name} είναι τώρα {version}.", "{name} ist jetzt {version}.", "{name} est maintenant en {version}.", "{name} est maintenant en {version}.", "{name} to teraz {version}.", "{name}: тепер версія {version}.";
    code_deleted(name: &str): "Deleted {name}.", "已删除 {name}。", "已刪除 {name}。", "{name} を削除しました。", "{name}을(를) 삭제했습니다.", "Se eliminó {name}.", "{name} удалён.", "{name} excluído.", "Το {name} διαγράφηκε.", "{name} gelöscht.", "{name} supprimé.", "{name} supprimé.", "Usunięto {name}.", "{name} видалено.";
    refused_no_script(name: &str): "{name} was not added: it has scripts, but nothing says which one the game should load.", "未添加 {name}：它包含脚本，但没有说明游戏应加载哪一个。", "未新增 {name}：它包含指令碼，但沒有說明遊戲應載入哪一個。", "{name} は追加されませんでした。スクリプトはありますが、ゲームがどれを読み込むべきか示されていません。", "{name}을(를) 추가하지 않았습니다. 스크립트는 있지만 게임이 무엇을 불러와야 하는지 나와 있지 않습니다.", "No se añadió {name}: tiene scripts, pero nada indica cuál debe cargar el juego.", "{name} не добавлен: в нём есть скрипты, но не указано, какой должна загружать игра.", "{name} não foi adicionado: tem scripts, mas nada diz qual o jogo deve carregar.", "Το {name} δεν προστέθηκε: έχει script, αλλά τίποτα δεν λέει ποιο πρέπει να φορτώσει το παιχνίδι.", "{name} wurde nicht hinzugefügt: Es enthält Skripte, aber nichts sagt, welches das Spiel laden soll.", "{name} n'a pas été ajouté : il a des scripts, mais rien n'indique lequel le jeu doit charger.", "{name} n'a pas été ajouté : il a des scripts, mais rien n'indique lequel le jeu doit charger.", "Nie dodano {name}: ma skrypty, ale nic nie wskazuje, który gra ma wczytać.", "{name} не додано: у ньому є скрипти, але не вказано, який має завантажувати гра.";
    refused_no_settings(name: &str): "{name} was not added: its override.cfg sets nothing the manager would use.", "未添加 {name}：它的 override.cfg 没有管理器会使用的设置。", "未新增 {name}：它的 override.cfg 沒有管理員會使用的設定。", "{name} は追加されませんでした。override.cfg にマネージャーが使う設定がありません。", "{name}을(를) 추가하지 않았습니다. override.cfg에 관리자가 사용할 설정이 없습니다.", "No se añadió {name}: su override.cfg no define nada que el gestor use.", "{name} не добавлен: в его override.cfg нет настроек, которые использует менеджер.", "{name} não foi adicionado: o override.cfg dele não define nada que o gerenciador use.", "Το {name} δεν προστέθηκε: το override.cfg του δεν ορίζει κάτι που θα χρησιμοποιούσε ο διαχειριστής.", "{name} wurde nicht hinzugefügt: Seine override.cfg setzt nichts, was der Manager verwenden würde.", "{name} n'a pas été ajouté : son override.cfg ne définit rien que le gestionnaire utiliserait.", "{name} n'a pas été ajouté : son override.cfg ne définit rien que le gestionnaire utiliserait.", "Nie dodano {name}: jego override.cfg nie ustawia niczego, z czego menedżer by skorzystał.", "{name} не додано: його override.cfg не задає нічого, що використав би менеджер.";
    refused_line(name: &str, line: usize): "{name} was not added: the manager can't combine line {line} of its override.cfg.", "未添加 {name}：管理器无法合并其 override.cfg 的第 {line} 行。", "未新增 {name}：管理員無法合併其 override.cfg 的第 {line} 行。", "{name} は追加されませんでした。override.cfg の {line} 行目は結合できません。", "{name}을(를) 추가하지 않았습니다. override.cfg의 {line}번째 줄은 합칠 수 없습니다.", "No se añadió {name}: el gestor no puede combinar la línea {line} de su override.cfg.", "{name} не добавлен: менеджер не может объединить строку {line} его override.cfg.", "{name} não foi adicionado: o gerenciador não consegue combinar a linha {line} do override.cfg dele.", "Το {name} δεν προστέθηκε: ο διαχειριστής δεν μπορεί να συνδυάσει τη γραμμή {line} του override.cfg του.", "{name} wurde nicht hinzugefügt: Der Manager kann Zeile {line} seiner override.cfg nicht zusammenführen.", "{name} n'a pas été ajouté : le gestionnaire ne peut pas combiner la ligne {line} de son override.cfg.", "{name} n'a pas été ajouté : le gestionnaire ne peut pas combiner la ligne {line} de son override.cfg.", "Nie dodano {name}: menedżer nie potrafi połączyć wiersza {line} jego override.cfg.", "{name} не додано: менеджер не може об'єднати рядок {line} його override.cfg.";
    refused_second_file(name: &str): "{name} was not added: its override.cfg loads a second settings file.", "未添加 {name}：它的 override.cfg 会加载第二个设置文件。", "未新增 {name}：它的 override.cfg 會載入第二個設定檔。", "{name} は追加されませんでした。override.cfg が別の設定ファイルを読み込みます。", "{name}을(를) 추가하지 않았습니다. override.cfg가 다른 설정 파일을 불러옵니다.", "No se añadió {name}: su override.cfg carga un segundo archivo de ajustes.", "{name} не добавлен: его override.cfg загружает второй файл настроек.", "{name} não foi adicionado: o override.cfg dele carrega um segundo arquivo de configurações.", "Το {name} δεν προστέθηκε: το override.cfg του φορτώνει δεύτερο αρχείο ρυθμίσεων.", "{name} wurde nicht hinzugefügt: Seine override.cfg lädt eine zweite Einstellungsdatei.", "{name} n'a pas été ajouté : son override.cfg charge un second fichier de paramètres.", "{name} n'a pas été ajouté : son override.cfg charge un second fichier de paramètres.", "Nie dodano {name}: jego override.cfg wczytuje drugi plik ustawień.", "{name} не додано: його override.cfg завантажує другий файл налаштувань.";
    code_replaces_parts(parts: &str): "This mod replaces part of the game ({parts}). The game or other mods may stop working.", "此模组会替换游戏的一部分（{parts}）。游戏或其他模组可能会停止工作。", "此模組會取代遊戲的一部分（{parts}）。遊戲或其他模組可能會停止運作。", "このMODはゲームの一部（{parts}）を置き換えます。ゲームやほかのMODが動かなくなることがあります。", "이 모드는 게임의 일부({parts})를 대체합니다. 게임이나 다른 모드가 작동하지 않을 수 있습니다.", "Este mod reemplaza una parte del juego ({parts}). El juego u otros mods pueden dejar de funcionar.", "Этот мод заменяет часть игры ({parts}). Игра или другие моды могут перестать работать.", "Este mod substitui parte do jogo ({parts}). O jogo ou outros mods podem parar de funcionar.", "Αυτό το mod αντικαθιστά μέρος του παιχνιδιού ({parts}). Το παιχνίδι ή άλλα mod μπορεί να σταματήσουν να λειτουργούν.", "Dieser Mod ersetzt einen Teil des Spiels ({parts}). Das Spiel oder andere Mods funktionieren dann möglicherweise nicht mehr.", "Ce mod remplace une partie du jeu ({parts}). Le jeu ou d'autres mods peuvent cesser de fonctionner.", "Ce mod remplace une partie du jeu ({parts}). Le jeu ou d'autres mods peuvent cesser de fonctionner.", "Ten mod zastępuje część gry ({parts}). Gra lub inne mody mogą przestać działać.", "Цей мод замінює частину гри ({parts}). Гра або інші моди можуть перестати працювати.";
    refused_unsafe(name: &str, file: &str): "{name} was not added: it holds a file the manager will not write: {file}", "未添加 {name}：它包含管理器不会写入的文件：{file}", "未新增 {name}：它包含管理員不會寫入的檔案：{file}", "{name} は追加されませんでした。マネージャーが書き込まないファイルがあります：{file}", "{name}을(를) 추가하지 않았습니다. 관리자가 쓰지 않는 파일이 들어 있습니다: {file}", "No se añadió {name}: contiene un archivo que el gestor no escribirá: {file}", "{name} не добавлен: в нём есть файл, который менеджер не будет записывать: {file}", "{name} não foi adicionado: contém um arquivo que o gerenciador não grava: {file}", "Το {name} δεν προστέθηκε: περιέχει αρχείο που ο διαχειριστής δεν θα γράψει: {file}", "{name} wurde nicht hinzugefügt: Es enthält eine Datei, die der Manager nicht schreibt: {file}", "{name} n'a pas été ajouté : il contient un fichier que le gestionnaire n'écrira pas : {file}", "{name} n'a pas été ajouté : il contient un fichier que le gestionnaire n'écrira pas : {file}", "Nie dodano {name}: zawiera plik, którego menedżer nie zapisze: {file}", "{name} не додано: у ньому є файл, який менеджер не записуватиме: {file}";
    // Folders in the mod and pilot lists.
    rename_folder(name: &str): "Rename {name}", "重命名 {name}", "重新命名 {name}", "{name} の名前を変更", "{name} 이름 바꾸기",
        "Cambiar nombre de {name}", "Переименовать {name}", "Renomear {name}", "Μετονομασία {name}", "{name} umbenennen", "Renommer {name}", "Renommer {name}", "Zmień nazwę {name}", "Перейменувати {name}";
    delete_folder_q(name: &str): "Delete the folder {name}?", "删除文件夹 {name}？", "刪除資料夾 {name}？", "フォルダ {name} を削除しますか？", "{name} 폴더를 삭제할까요?",
        "¿Eliminar la carpeta {name}?", "Удалить папку {name}?", "Excluir a pasta {name}?", "Διαγραφή του φακέλου {name};", "Ordner {name} löschen?", "Supprimer le dossier {name} ?", "Supprimer le dossier {name}?", "Usunąć folder {name}?", "Видалити папку {name}?";
    categorize_q(n: usize): "Mods to sort into folders: {n}", "分类到文件夹的模组：{n}", "分類到資料夾的模組：{n}", "フォルダに分類するMOD：{n}", "폴더로 분류할 모드: {n}",
        "Mods para ordenar en carpetas: {n}", "Модов для раскладки по папкам: {n}", "Mods para organizar em pastas: {n}", "Mod για ταξινόμηση σε φακέλους: {n}", "In Ordner zu sortierende Mods: {n}", "Mods à ranger dans des dossiers : {n}", "Mods à classer dans des dossiers : {n}", "Mody do ułożenia w folderach: {n}", "Модів для розкладання по папках: {n}";
    folder_count(name: &str, n: usize): "{name}: {n}", "{name}：{n}", "{name}：{n}", "{name}：{n}", "{name}: {n}",
        "{name}: {n}", "{name}: {n}", "{name}: {n}", "{name}: {n}", "{name}: {n}", "{name} : {n}", "{name} : {n}", "{name}: {n}", "{name}: {n}";
    folder_on(on: usize, n: usize): "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}",
        "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}", "{on}/{n}";
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// The `{…}` values a text takes, without the English plural ending.
    fn values(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}'))
            .map(|(name, _)| name)
            .filter(|name| *name != "s")
            .collect()
    }

    #[test]
    fn every_language_says_every_value() {
        for text in FILLED {
            for other in &text[1..] {
                assert_eq!(values(other), values(text[0]), "{other}");
            }
        }
        for text in FIXED.iter().chain(FILLED) {
            assert!(text.iter().all(|t| !t.trim().is_empty()), "{text:?}");
        }
    }

    #[test]
    fn every_language_can_be_set() {
        // `set_lang` stores the position, so `ALL` has to follow the declaration.
        for (index, lang) in Lang::ALL.into_iter().enumerate() {
            assert_eq!(lang as usize, index, "{lang:?}");
        }
    }

    #[test]
    fn a_locale_picks_its_language() {
        for (tag, lang) in [
            ("en-US", Lang::En),
            ("it-IT", Lang::En),
            ("de-AT", Lang::De),
            ("fr-FR", Lang::Fr),
            ("fr-CH", Lang::Fr),
            ("fr-CA", Lang::FrCa),
            ("pl-PL", Lang::Pl),
            ("uk-UA", Lang::Uk),
            ("es-MX", Lang::Es),
            ("ru-RU", Lang::Ru),
            ("pt-BR", Lang::PtBr),
            ("pt_PT", Lang::PtBr),
            ("el-GR", Lang::El),
            ("ja-JP", Lang::Ja),
            ("ko-KR", Lang::Ko),
            ("ko", Lang::Ko),
            ("zh-CN", Lang::ZhHans),
            ("zh-SG", Lang::ZhHans),
            ("zh-TW", Lang::ZhHant),
            ("zh-Hant-HK", Lang::ZhHant),
            ("zh-Hans-HK", Lang::ZhHans),
        ] {
            assert_eq!(Lang::from_locale(tag), lang, "{tag}");
        }
    }
}
