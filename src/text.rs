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
}

impl Lang {
    /// The language of a locale tag such as `zh-TW` or `ja-JP`.
    pub fn from_locale(tag: &str) -> Self {
        let tag = tag.to_ascii_lowercase().replace('_', "-");
        let has = |part: &str| tag.split('-').any(|p| p == part);
        match tag.split('-').next() {
            Some("ja") => Self::Ja,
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
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::ZhHans,
        2 => Lang::ZhHant,
        3 => Lang::Ja,
        _ => Lang::En,
    }
}

/// Fixed text.
macro_rules! fixed {
    ($($name:ident: $en:literal, $hans:literal, $hant:literal, $ja:literal;)*) => {
        $(pub fn $name() -> &'static str {
            match lang() {
                Lang::En => $en,
                Lang::ZhHans => $hans,
                Lang::ZhHant => $hant,
                Lang::Ja => $ja,
            }
        })*
        #[cfg(test)]
        const FIXED: &[[&str; 4]] = &[$([$en, $hans, $hant, $ja]),*];
    };
}

/// Text with values in it. `{s}` is an English plural ending, which the others leave out.
macro_rules! filled {
    ($($name:ident($($arg:ident: $ty:ty),+): $en:literal, $hans:literal, $hant:literal, $ja:literal;)*) => {
        $(pub fn $name($($arg: $ty),+) -> String {
            match lang() {
                Lang::En => format!($en),
                Lang::ZhHans => format!($hans),
                Lang::ZhHant => format!($hant),
                Lang::Ja => format!($ja),
            }
        })*
        #[cfg(test)]
        const FILLED: &[[&str; 4]] = &[$([$en, $hans, $hant, $ja]),*];
    };
}

fixed! {
    // The switch above each list.
    show_all: "All", "全部", "全部", "すべて";
    show_enabled: "Enabled", "已启用", "已啟用", "有効";
    show_disabled: "Disabled", "已停用", "已停用", "無効";
    // The top bar, the settings and the status bar.
    version_unknown: "version unknown", "版本未知", "版本未知", "バージョン不明";
    unknown: "unknown", "未知", "未知", "不明";
    game_folder_not_found: "Game folder not found", "未找到游戏文件夹", "找不到遊戲資料夾", "ゲームフォルダーが見つかりません";
    choose: "Choose…", "选择…", "選擇…", "選択…";
    tab_editor: "Mod Editor", "模组编辑器", "模組編輯器", "MODエディター";
    settings_hover: "Settings: game folder, mods and pilots folders, theme, language", "设置：游戏文件夹、模组和驾驶员文件夹、主题、语言", "設定：遊戲資料夾、模組與駕駛員資料夾、主題、語言", "設定：ゲームフォルダー、MODとパイロットのフォルダー、テーマ、言語";
    refresh: "Refresh", "刷新", "重新整理", "更新";
    refresh_hover: "Read the game, mods and custom pilots folders again", "重新读取游戏、模组和自定义驾驶员文件夹", "重新讀取遊戲、模組與自訂駕駛員資料夾", "ゲーム、MOD、カスタムパイロットのフォルダーを読み直します";
    launch: "Launch", "启动游戏", "啟動遊戲", "ゲーム起動";
    launch_hover: "Deploy the ticked mods, then start the game", "部署勾选的模组，然后启动游戏", "部署勾選的模組，然後啟動遊戲", "チェックしたMODを配置してからゲームを起動します";
    unsaved_launch_q: "Launch the game with unsaved changes?", "有未保存的修改，仍要启动游戏吗？", "有未儲存的修改，仍要啟動遊戲嗎？", "未保存の変更があります。ゲームを起動しますか？";
    unsaved_launch_warning: "Unsaved changes in the Mod Editor or a pilot's background are not included in this run. Save or discard them first to use them.", "未保存的模组编辑或驾驶员背景修改不会包含在本次游戏中。如果要让它们生效，请先保存或放弃修改。", "未儲存的模組編輯或駕駛員背景修改不會包含在本次遊戲中。如果要讓它們生效，請先儲存或捨棄修改。", "MODエディターやパイロットの背景の未保存の変更は、今回の起動には反映されません。反映するには、先に保存するか変更を破棄してください。";
    launch_anyway: "Launch anyway", "仍然启动", "仍然啟動", "このまま起動";
    dismiss: "Dismiss", "关闭", "關閉", "閉じる";
    settings: "Settings", "设置", "設定", "設定";
    close: "Close", "关闭", "關閉", "閉じる";
    game_folder: "GAME FOLDER", "游戏文件夹", "遊戲資料夾", "ゲームフォルダー";
    not_found_yet: "Not found yet", "尚未找到", "尚未找到", "まだ見つかりません";
    change: "Change…", "更改…", "變更…", "変更…";
    game_folder_hover: "Choose the folder that contains NDIV.exe", "选择包含 NDIV.exe 的文件夹", "選擇包含 NDIV.exe 的資料夾", "NDIV.exe があるフォルダーを選びます";
    mods_folder: "MODS FOLDER", "模组文件夹", "模組資料夾", "MODフォルダー";
    mods_folder_hover: "Choose the folder your mods are built into", "选择模组构建输出的文件夹", "選擇模組建置輸出的資料夾", "MODのビルド先フォルダーを選びます";
    use_default: "Use default", "使用默认", "使用預設", "既定に戻す";
    default_mods_hover: "Use the store folder beside the manager", "使用管理器旁边的 store 文件夹", "使用管理器旁邊的 store 資料夾", "マネージャーと同じ場所の store フォルダーを使います";
    pilots_folder: "CUSTOM PILOTS FOLDER", "自定义驾驶员文件夹", "自訂駕駛員資料夾", "カスタムパイロットのフォルダー";
    pilots_folder_hover: "Choose the folder your .glb models are in", "选择存放 .glb 模型的文件夹", "選擇存放 .glb 模型的資料夾", ".glb モデルがあるフォルダーを選びます";
    default_pilots_hover: "Use the custom_pilots folder beside the manager", "使用管理器旁边的 custom_pilots 文件夹", "使用管理器旁邊的 custom_pilots 資料夾", "マネージャーと同じ場所の custom_pilots フォルダーを使います";
    theme: "THEME", "主题", "主題", "テーマ";
    theme_system: "System", "跟随系统", "跟隨系統", "システム";
    theme_light: "Light", "浅色", "淺色", "ライト";
    theme_dark: "Dark", "深色", "深色", "ダーク";
    language: "LANGUAGE", "语言", "語言", "言語";
    language_system: "System", "跟随系统", "跟隨系統", "システム";
    done: "Done", "完成", "完成", "完了";
    delete_permanent: "This cannot be undone. The files are permanently deleted, not moved to the Recycle Bin.", "此操作无法撤销。文件会被永久删除，不会移到回收站。", "此操作無法復原。檔案會被永久刪除，不會移到資源回收筒。", "この操作は元に戻せません。ファイルはごみ箱に移されず、完全に削除されます。";
    delete: "Delete", "删除", "刪除", "削除";
    cancel: "Cancel", "取消", "取消", "キャンセル";
    watching: "watching for new builds", "正在监视新构建", "正在監看新建置", "新しいビルドを監視中";
    not_watching: "not watching", "未在监视", "未在監看", "監視していません";
    game_running: "game running", "游戏运行中", "遊戲執行中", "ゲーム実行中";

    // The mod list and the pane beside it.
    all_fields: "All fields", "所有字段", "所有欄位", "すべての項目";
    field_name: "Name", "名称", "名稱", "名前";
    field_version: "Version", "版本", "版本", "バージョン";
    field_game_version: "Game version", "游戏版本", "遊戲版本", "ゲームバージョン";
    field_author: "Author", "作者", "作者", "作者";
    hint_all: "Filter mods: name, version, game version, author…", "筛选模组：名称、版本、游戏版本、作者…", "篩選模組：名稱、版本、遊戲版本、作者…", "MODを絞り込み：名前、バージョン、ゲームバージョン、作者…";
    hint_name: "Filter by name…", "按名称筛选…", "依名稱篩選…", "名前で絞り込み…";
    hint_version: "Filter by mod version…", "按模组版本筛选…", "依模組版本篩選…", "MODのバージョンで絞り込み…";
    hint_game_version: "Filter by game version, such as 0.7…", "按游戏版本筛选，例如 0.7…", "依遊戲版本篩選，例如 0.7…", "ゲームバージョンで絞り込み（例：0.7）…";
    hint_author: "Filter by author…", "按作者筛选…", "依作者篩選…", "作者で絞り込み…";
    edit: "Edit", "编辑", "編輯", "編集";
    edit_hover: "Open in Mod Editor", "在模组编辑器中打开", "在模組編輯器中開啟", "MODエディターで開きます";
    edit_disabled_hover: "This mod has no gun or shield to edit", "此模组没有可编辑的枪械或盾牌", "此模組沒有可編輯的槍械或盾牌", "このMODには編集できる銃やシールドがありません";
    open_location: "Open file location", "打开文件所在位置", "開啟檔案位置", "ファイルの場所を開く";
    select_all: "Select All", "全选", "全選", "すべて選択";
    deselect_all: "Deselect All", "取消全选", "取消全選", "選択をすべて解除";
    disable: "Disable", "停用", "停用", "無効にする";
    enable: "Enable", "启用", "啟用", "有効にする";
    installed: "INSTALLED", "已安装", "已安裝", "インストール済み";
    filter_field_hover: "What the filter box searches", "筛选框搜索的内容", "篩選框搜尋的內容", "絞り込み欄の検索対象";
    col_name: "NAME", "名称", "名稱", "名前";
    col_version: "VERSION", "版本", "版本", "版";
    col_game: "GAME", "游戏版本", "遊戲版本", "対応版";
    col_author: "AUTHOR", "作者", "作者", "作者";
    col_added: "ADDED", "添加日期", "新增日期", "追加日";
    col_format: "FORMAT", "格式", "格式", "形式";
    not_in_mods_folder: "NOT IN MODS FOLDER", "不在模组文件夹中", "不在模組資料夾中", "MODフォルダーにありません";
    badge_missing: "MISSING", "缺失", "缺少", "不足";
    missing_hover: "Ticked, but not in the mods folder right now. Click to untick it.", "已勾选，但目前不在模组文件夹中。点击可取消勾选。", "已勾選，但目前不在模組資料夾中。點一下可取消勾選。", "チェックされていますが、現在MODフォルダーにありません。クリックするとチェックを外します。";
    mods_header: "MODS", "模组", "模組", "MOD";
    no_mods: "No mods yet.", "还没有模组。", "還沒有模組。", "MODはまだありません。";
    drop_mod: "Drop a .zip or mod folder onto this window to add one.", "将 .zip 或模组文件夹拖到此窗口即可添加。", "將 .zip 或模組資料夾拖到此視窗即可新增。", ".zip かMODフォルダーをこのウィンドウにドロップすると追加できます。";
    badge_waiting: "WAITING", "等待中", "等待中", "待機中";
    badge_conflict: "CONFLICT", "冲突", "衝突", "競合";
    no_description: "(no description)", "（无描述）", "（無說明）", "（説明なし）";
    no_mod_match: "No mods match the filter.", "没有符合筛选条件的模组。", "沒有符合篩選條件的模組。", "条件に合うMODはありません。";
    badge_junction: "JUNCTION", "目录联接", "目錄連接", "ジャンクション";
    badge_hardlink: "HARDLINK", "硬链接", "硬連結", "ハードリンク";
    badge_copy: "COPY", "副本", "副本", "コピー";
    in_game_folder: "IN GAME MODS FOLDER", "游戏模组文件夹中", "遊戲模組資料夾中", "ゲームのMODフォルダー内";
    nothing_linked: "   Nothing linked yet. Tick mods and press Launch.", "   尚未链接任何内容。勾选模组后按“启动游戏”。", "   尚未連結任何內容。勾選模組後按「啟動遊戲」。", "   まだ何もリンクされていません。MODにチェックを入れて「ゲーム起動」を押してください。";
    ticked_off_hover: "Ticked off: removed from the game's mods folder on Launch.", "已取消勾选：启动时会从游戏的模组文件夹中移除。", "已取消勾選：啟動時會從遊戲的模組資料夾中移除。", "チェックを外したため、起動時にゲームのMODフォルダーから削除されます。";
    badge_on_launch: "ON LAUNCH", "启动时", "啟動時", "起動時";
    on_launch_hover: "Linked when you press Launch. The first time, tick it in the game's MODS menu and restart.", "按“启动游戏”时链接。首次使用时，请在游戏的 MODS 菜单中勾选并重启游戏。", "按「啟動遊戲」時連結。首次使用時，請在遊戲的 MODS 選單中勾選並重新啟動遊戲。", "「ゲーム起動」を押すとリンクされます。初回はゲームの MODS メニューでチェックして再起動してください。";
    conflicts_header: "CONFLICTS", "冲突", "衝突", "競合";
    no_conflicts: "   No conflicts between the mods that are on.", "   已启用的模组之间没有冲突。", "   已啟用的模組之間沒有衝突。", "   有効なMODの間に競合はありません。";
    how_it_works: "HOW IT WORKS", "使用说明", "使用說明", "使い方";
    help_drop_mod: "Drop a .zip or mod folder onto this window to add it to the mods folder.", "将 .zip 或模组文件夹拖到此窗口，即可添加到模组文件夹。", "將 .zip 或模組資料夾拖到此視窗，即可加入模組資料夾。", ".zip かMODフォルダーをこのウィンドウにドロップすると、MODフォルダーに追加されます。";
    help_tick: "Tick a mod and press Launch to link it into the game.", "勾选模组并按“启动游戏”，即可链接到游戏中。", "勾選模組並按「啟動遊戲」，即可連結到遊戲中。", "MODにチェックを入れて「ゲーム起動」を押すと、ゲームにリンクされます。";
    help_select: "Click a row to select it, with Shift or Ctrl for more. Right-click to edit, find or delete it.", "点击一行即可选中，按住 Shift 或 Ctrl 可多选。右键可编辑、查找或删除。", "點一下列即可選取，按住 Shift 或 Ctrl 可多選。按右鍵可編輯、尋找或刪除。", "行をクリックで選択、Shift や Ctrl で複数選択できます。右クリックで編集、場所の表示、削除ができます。";
    help_first_tick: "A mod linked for the first time must be ticked once in the game's MODS menu, then restart the game.", "首次链接的模组必须在游戏的 MODS 菜单中勾选一次，然后重启游戏。", "首次連結的模組必須在遊戲的 MODS 選單中勾選一次，然後重新啟動遊戲。", "初めてリンクしたMODは、ゲームの MODS メニューで一度チェックしてから、ゲームを再起動してください。";
    help_load_order: "Load order is set in the game's MODS menu: the mod lower in that list wins a conflict.", "加载顺序在游戏的 MODS 菜单中设置：冲突时以列表中靠下的模组为准。", "載入順序在遊戲的 MODS 選單中設定：衝突時以清單中較下方的模組為準。", "読み込み順はゲームの MODS メニューで設定します。競合した場合は一覧で下にあるMODが優先されます。";

    // Profiles.
    profile: "PROFILE", "配置档", "設定檔", "プロファイル";
    profiles_unreadable: "profiles.json could not be read", "无法读取 profiles.json", "無法讀取 profiles.json", "profiles.json を読み込めませんでした";
    profile_hover: "Each profile keeps its own ticks. Launch applies the one shown.", "每个配置档保存各自的勾选状态。启动时应用当前显示的配置档。", "每個設定檔各自保存勾選狀態。啟動時套用目前顯示的設定檔。", "プロファイルごとにチェック状態を保存します。起動時は表示中のものが適用されます。";
    new: "New…", "新建…", "新增…", "新規…";
    new_hover: "A new profile with the same ticks as this one", "新建一个与当前勾选状态相同的配置档", "新增一個與目前勾選狀態相同的設定檔", "現在と同じチェック状態の新しいプロファイルを作ります";
    rename_more: "Rename…", "重命名…", "重新命名…", "名前を変更…";
    delete_more: "Delete…", "删除…", "刪除…", "削除…";
    delete_profile_hover: "Delete this profile. The mods are kept.", "删除此配置档。模组会保留。", "刪除此設定檔。模組會保留。", "このプロファイルを削除します。MODは残ります。";
    only_profile: "The only profile can't be deleted", "唯一的配置档无法删除", "唯一的設定檔無法刪除", "最後のプロファイルは削除できません";
    new_profile: "New profile", "新建配置档", "新增設定檔", "新しいプロファイル";
    create: "Create", "创建", "建立", "作成";
    rename: "Rename", "重命名", "重新命名", "名前を変更";
    ticks_lost: "Its ticks are lost. The mods are kept.", "它的勾选状态会丢失。模组会保留。", "它的勾選狀態會遺失。模組會保留。", "チェック状態は失われます。MODは残ります。";
    profile_name: "Profile name", "配置档名称", "設定檔名稱", "プロファイル名";
    type_a_name: "Type a name.", "请输入名称。", "請輸入名稱。", "名前を入力してください。";
    name_too_long: "That name is too long.", "名称太长。", "名稱太長。", "名前が長すぎます。";
    name_taken: "There is already a profile with that name.", "已存在同名的配置档。", "已有同名的設定檔。", "同じ名前のプロファイルがあります。";

    // Localizations.
    drop_translation: "Drop a .po translation onto this window to add it.", "将 .po 翻译文件拖到此窗口即可添加。", "將 .po 翻譯檔拖到此視窗即可新增。", ".po 翻訳ファイルをこのウィンドウにドロップすると追加できます。";
    no_translation_match: "No translations match the filter.", "没有符合筛选条件的翻译。", "沒有符合篩選條件的翻譯。", "条件に合う翻訳はありません。";
    col_language: "LANGUAGE", "语言", "語言", "言語";
    translation_off: "Not in the game. Tick the box to add it.", "不在游戏中。勾选即可添加。", "不在遊戲中。勾選即可新增。", "ゲームに入っていません。チェックすると追加します。";
    translation_linked: "In the game. Untick the box to take it out.", "已在游戏中。取消勾选即可移出。", "已在遊戲中。取消勾選即可移出。", "ゲームに入っています。チェックを外すと取り除きます。";
    translation_in_game: "Put in the game's user-dropbox folder by hand. Unticking moves it into your translations folder.", "手动放入游戏 user-dropbox 文件夹的文件。取消勾选会将其移到你的翻译文件夹。", "手動放入遊戲 user-dropbox 資料夾的檔案。取消勾選會將其移到你的翻譯資料夾。", "ゲームの user-dropbox フォルダーに手動で入れたファイルです。チェックを外すと翻訳フォルダーに移します。";
    help_drop_translation: "Drop a .po onto this window to add it. A file of the same name replaces the old one.", "将 .po 拖到此窗口即可添加。同名文件会替换旧文件。", "將 .po 拖到此視窗即可新增。同名檔案會取代舊檔案。", ".po をこのウィンドウにドロップすると追加されます。同じ名前のファイルは置き換えられます。";
    help_tick_translation: "A tick takes effect at once, with the game closed.", "勾选在游戏关闭时立即生效。", "勾選在遊戲關閉時立即生效。", "チェックはゲームを閉じていればすぐに反映されます。";
    help_pick_language: "Then pick the language in the game, under SETTINGS > GAMEPLAY > LANGUAGE.", "然后在游戏的 SETTINGS > GAMEPLAY > LANGUAGE 中选择语言。", "然後在遊戲的 SETTINGS > GAMEPLAY > LANGUAGE 中選擇語言。", "その後、ゲームの SETTINGS > GAMEPLAY > LANGUAGE で言語を選びます。";
    translations_folder: "LOCALIZATIONS FOLDER", "本地化文件夹", "在地化資料夾", "翻訳ファイルのフォルダー";
    translations_folder_hover: "Choose the folder your .po files are in", "选择存放 .po 文件的文件夹", "選擇存放 .po 檔案的資料夾", ".po ファイルがあるフォルダーを選びます";
    default_translations_hover: "Use the localizations folder beside the manager", "使用管理器旁边的 localizations 文件夹", "使用管理器旁邊的 localizations 資料夾", "マネージャーと同じ場所の localizations フォルダーを使います";
    choose_translations_dialog: "Choose the folder your translation files are in", "选择存放翻译文件的文件夹", "選擇存放翻譯檔的資料夾", "翻訳ファイルがあるフォルダーを選択";
    close_before_translations: "Close the game before switching translations.", "切换翻译前请先关闭游戏。", "切換翻譯前請先關閉遊戲。", "翻訳を切り替える前にゲームを閉じてください。";
    games_own_translations_folder: "That is the game's own user-dropbox folder. Choose another one.", "这是游戏自身的 user-dropbox 文件夹，请另选一个。", "這是遊戲本身的 user-dropbox 資料夾，請另選一個。", "そこはゲーム本体の user-dropbox フォルダーです。別の場所を選んでください。";

    // Custom pilots.
    drop_pilot: "Drop a .glb onto this window to add a pilot.", "将 .glb 拖到此窗口即可添加驾驶员。", "將 .glb 拖到此視窗即可新增駕駛員。", ".glb をこのウィンドウにドロップするとパイロットを追加できます。";
    no_pilot_match: "No pilots match the filter.", "没有符合筛选条件的驾驶员。", "沒有符合篩選條件的駕駛員。", "条件に合うパイロットはいません。";
    badge_unsaved: "UNSAVED", "未保存", "未儲存", "未保存";
    badge_added_in_game: "ADDED IN GAME", "游戏内添加", "遊戲內新增", "ゲーム内で追加";
    pilot_off: "Not in the game. Tick the box to add it.", "不在游戏中。勾选即可添加。", "不在遊戲中。勾選即可新增。", "ゲームに入っていません。チェックすると追加します。";
    pilot_linked: "Linked into the game. Untick the box to take it out.", "已链接到游戏中。取消勾选即可移出。", "已連結到遊戲中。取消勾選即可移出。", "ゲームにリンク中です。チェックを外すと取り除きます。";
    pilot_in_game: "Added from the game's menu. Unticking moves it into your pilots folder.", "由游戏菜单添加。取消勾选会将其移到你的驾驶员文件夹。", "由遊戲選單新增。取消勾選會將其移到你的駕駛員資料夾。", "ゲームのメニューから追加されました。チェックを外すとパイロットフォルダーに移します。";
    help_drop_pilot: "Drop a .glb onto this window to add it.", "将 .glb 拖到此窗口即可添加。", "將 .glb 拖到此視窗即可新增。", ".glb をこのウィンドウにドロップすると追加されます。";
    help_preview_pilot: "Click a row to preview it, with Shift or Ctrl to select more. Right-click to find or delete it.", "点击一行即可预览，按住 Shift 或 Ctrl 可多选。右键可查找或删除。", "點一下列即可預覽，按住 Shift 或 Ctrl 可多選。按右鍵可尋找或刪除。", "行をクリックでプレビュー、Shift や Ctrl で複数選択できます。右クリックで場所の表示や削除ができます。";
    help_tick_pilot: "A tick takes effect at once, with the game closed.", "勾选在游戏关闭时立即生效。", "勾選在遊戲關閉時立即生效。", "チェックはゲームを閉じていればすぐに反映されます。";
    help_pick_character: "Pick which character the pilot replaces in the game, under MODS > CUSTOM PILOTS.", "在游戏的 MODS > CUSTOM PILOTS 中选择驾驶员要替换的角色。", "在遊戲的 MODS > CUSTOM PILOTS 中選擇駕駛員要取代的角色。", "どのキャラクターと差し替えるかは、ゲームの MODS > CUSTOM PILOTS で選びます。";
    click_pilot: "Click a pilot to preview it.", "点击驾驶员即可预览。", "點一下駕駛員即可預覽。", "パイロットをクリックするとプレビューします。";
    profile_image: "PROFILE IMAGE", "头像", "頭像", "プロフィール画像";
    preview_controls: "  Drag to rotate · scroll to zoom · right-drag to move · double-click to reset", "  拖动旋转 · 滚轮缩放 · 右键拖动平移 · 双击重置", "  拖曳旋轉 · 滾輪縮放 · 右鍵拖曳平移 · 按兩下重設", "  ドラッグで回転 · スクロールで拡大縮小 · 右ドラッグで移動 · ダブルクリックでリセット";
    background: "BACKGROUND", "背景设定", "背景設定", "背景設定";
    fix_by_hand: "Fix the file by hand. The manager won't write over it.", "请手动修复该文件。管理器不会覆盖它。", "請手動修復該檔案。管理器不會覆寫它。", "ファイルを手動で直してください。マネージャーは上書きしません。";
    background_hint: "Who this pilot is and how they talk, for the game's AI chat.", "这位驾驶员是谁、说话方式如何，供游戏的 AI 聊天使用。", "這位駕駛員是誰、說話方式如何，供遊戲的 AI 聊天使用。", "このパイロットの人物像や話し方。ゲームのAIチャットで使われます。";
    save: "Save", "保存", "儲存", "保存";
    save_background_hover: "Write this text into the pilot's pilot.json", "将此文本写入驾驶员的 pilot.json", "將此文字寫入駕駛員的 pilot.json", "この文章をパイロットの pilot.json に書き込みます";
    revert: "Revert", "还原", "還原", "元に戻す";
    revert_hover: "Go back to the saved text", "恢复为已保存的文本", "回復為已儲存的文字", "保存済みの文章に戻します";
    close_game_to_save: "Close the game to save.", "关闭游戏后才能保存。", "關閉遊戲後才能儲存。", "保存するにはゲームを閉じてください。";
    not_saved_yet: "Not saved yet.", "尚未保存。", "尚未儲存。", "まだ保存していません。";

    // Portraits and the model preview.
    portrait_no_folder: "No folder yet. Tick this pilot once, then add portrait.png to it.", "还没有文件夹。先勾选一次此驾驶员，再把 portrait.png 放进去。", "還沒有資料夾。先勾選一次此駕駛員，再把 portrait.png 放進去。", "フォルダーがまだありません。一度チェックしてから portrait.png を入れてください。";
    portrait_missing: "No portrait.png in this pilot's folder.", "此驾驶员的文件夹中没有 portrait.png。", "此駕駛員的資料夾中沒有 portrait.png。", "このパイロットのフォルダーに portrait.png がありません。";
    portrait_unreadable: "Can't open portrait.png. Check that the file can be read.", "无法打开 portrait.png。请检查文件是否可读。", "無法開啟 portrait.png。請檢查檔案是否可讀取。", "portrait.png を開けません。ファイルが読めるか確認してください。";
    portrait_too_large: "portrait.png is too large. Use a PNG up to 2048 × 2048 pixels.", "portrait.png 过大。请使用不超过 2048 × 2048 像素的 PNG。", "portrait.png 過大。請使用不超過 2048 × 2048 像素的 PNG。", "portrait.png が大きすぎます。2048 × 2048 ピクセル以下のPNGを使ってください。";
    portrait_invalid: "Can't read portrait.png. Replace it with a valid PNG.", "无法读取 portrait.png。请换成有效的 PNG。", "無法讀取 portrait.png。請換成有效的 PNG。", "portrait.png を読み込めません。正しいPNGに差し替えてください。";
    model_unreadable: "the model could not be read", "无法读取模型", "無法讀取模型", "モデルを読み込めませんでした";
    no_model_file: "No model file.", "没有模型文件。", "沒有模型檔案。", "モデルファイルがありません。";
    loading: "Loading…", "加载中…", "載入中…", "読み込み中…";
    model_too_large: "the model is too large for the preview", "模型过大，无法预览", "模型過大，無法預覽", "モデルが大きすぎてプレビューできません";
    model_damaged: "the model file is damaged", "模型文件已损坏", "模型檔案已損毀", "モデルファイルが壊れています";
    not_glb: "this is not a binary glTF file", "这不是二进制 glTF 文件", "這不是二進位 glTF 檔案", "バイナリ glTF ファイルではありません";
    model_no_scene: "the model has no scene", "模型中没有场景", "模型中沒有場景", "モデルにシーンがありません";
    model_bad_triangle: "the model has a triangle that points outside it", "模型中有三角形引用了超出范围的顶点", "模型中有三角形參照了超出範圍的頂點", "モデルに範囲外を参照する三角形があります";
    model_no_triangles: "the model has no triangles", "模型中没有三角形", "模型中沒有三角形", "モデルに三角形がありません";

    // The mod editor.
    preview_model: "Preview model", "预览模型", "預覽模型", "モデルをプレビュー";
    adjust_in_3d: "Adjust in 3D", "在 3D 中调整", "在 3D 中調整", "3D で調整";
    adjust_in_3d_help: "Open the model preview and drag the colored arrows to place the alternate fire point.", "打开模型预览，拖动彩色箭头放置副武器发射点。", "開啟模型預覽，拖曳彩色箭頭放置副武器發射點。", "モデルプレビューを開き、色付きの矢印をドラッグして副兵装の発射点を置きます。";
    point_tool_controls: "  Drag a colored arrow to move the point · drag elsewhere to rotate · right-drag to pan · scroll to zoom", "  拖动彩色箭头移动发射点 · 拖动其他位置旋转 · 右键拖动平移 · 滚轮缩放", "  拖曳彩色箭頭移動發射點 · 拖曳其他位置旋轉 · 右鍵拖曳平移 · 滾輪縮放", "  色付きの矢印をドラッグして点を移動 · 他をドラッグで回転 · 右ドラッグで移動 · スクロールで拡大縮小";
    no_weapon_model: "No .glb to show. The mod may ship only Godot's imported model.", "没有可显示的 .glb。此模组可能只包含 Godot 导入后的模型。", "沒有可顯示的 .glb。此模組可能只包含 Godot 匯入後的模型。", "表示できる .glb がありません。このMODには Godot でインポート済みのモデルしかない可能性があります。";
    play: "Play", "播放", "播放", "再生";
    stop: "Stop", "停止", "停止", "停止";
    cant_play_games_own: "The game's sounds are packed inside the game, so only your own files can be played.", "游戏自带的声音封装在游戏内部，只能播放你自己的文件。", "遊戲自帶的聲音封裝在遊戲內部，只能播放你自己的檔案。", "ゲームの効果音はゲーム内にまとめられているため、自分で追加したファイルのみ再生できます。";
    sound_missing: "That sound file isn't in the mod.", "模组中没有该声音文件。", "模組中沒有該聲音檔案。", "その音声ファイルはMODにありません。";
    no_audio_output: "Can't open an audio output device.", "无法打开音频输出设备。", "無法開啟音訊輸出裝置。", "音声出力デバイスを開けません。";
    editor_filter: "Filter by mod or weapon…", "按模组或武器筛选…", "依模組或武器篩選…", "MOD名や武器名で絞り込み…";
    badge_gun: "GUN", "枪械", "槍械", "銃";
    badge_shield: "SHIELD", "盾牌", "盾牌", "シールド";
    no_items: "No installed mod has a gun or a shield.", "已安装的模组中没有枪械或盾牌。", "已安裝的模組中沒有槍械或盾牌。", "インストール済みのMODに銃やシールドはありません。";
    nothing_matches: "Nothing matches the filter.", "没有符合筛选条件的项目。", "沒有符合篩選條件的項目。", "条件に合うものはありません。";
    pick_item: "Pick a gun or a shield on the left.", "在左侧选择枪械或盾牌。", "在左側選擇槍械或盾牌。", "左の一覧から銃かシールドを選んでください。";
    overwritten: "The mod was rebuilt or updated after your last save, so your changes are gone. Saving again keeps the new file as the original.", "上次保存后该模组被重新构建或更新，你的修改已丢失。再次保存时会把新文件当作原始文件。", "上次儲存後該模組被重新建置或更新，你的修改已遺失。再次儲存時會把新檔案當作原始檔案。", "前回の保存後にMODが再ビルドまたは更新されたため、変更は失われました。もう一度保存すると、新しいファイルが元のファイルになります。";
    multiplayer: "In multiplayer everyone needs the same files, so share your edited mod with the people you play with.", "多人游戏要求所有人的文件一致，请把修改后的模组分享给一起玩的人。", "多人遊戲要求所有人的檔案一致，請把修改後的模組分享給一起玩的人。", "マルチプレイでは全員が同じファイルを必要とします。編集したMODは一緒に遊ぶ人と共有してください。";
    shield_card: "SHIELD", "盾牌", "盾牌", "シールド";
    firepower: "FIREPOWER", "火力", "火力", "火力";
    ammo: "AMMO", "弹药", "彈藥", "弾薬";
    handling: "HANDLING", "操控", "操控", "操作性";
    fire_control_card: "FIRE CONTROL", "射击控制", "射擊控制", "射撃管制";
    calibre: "Calibre", "口径", "口徑", "口径表示";
    calibre_help: "What the LORE HUD shows for this gun: 57 shows 57mm, or type up to 8 characters such as .50 CAL. Game version 0.7.8 or newer; without it the HUD shows 36mm.", "LORE 平视显示器上显示的口径：输入 57 显示 57mm，或输入最多 8 个字符，如 .50 CAL。需要游戏版本 0.7.8 或更新；留空则显示 36mm。", "LORE 抬頭顯示器上顯示的口徑：輸入 57 顯示 57mm，或輸入最多 8 個字元，如 .50 CAL。需要遊戲版本 0.7.8 或更新；留空則顯示 36mm。", "LORE HUD に表示される口径。57 なら 57mm、または .50 CAL のように最大8文字。ゲームバージョン 0.7.8 以降が必要。空欄なら 36mm と表示されます。";
    positioning_card: "POSITIONING", "持握位置", "持握位置", "構え位置";
    positioning_note: "Where the hands and the butt go on a two-handed gun, in the model's units. Leave a point at default and the game holds the gun the way the Type 87 Support is held. Needs game version 0.7.8 for two_palm and the butt to take effect.", "双手枪械上双手与枪托的位置，单位与模型一致。保持默认时，游戏按 87 式支援炮的持握方式持枪。two_palm 和枪托需要游戏版本 0.7.8。", "雙手槍械上雙手與槍托的位置，單位與模型一致。保持預設時，遊戲依 87 式支援炮的持握方式持槍。two_palm 和槍托需要遊戲版本 0.7.8。", "両手持ちの銃で、手と銃床が来る位置（モデルの単位）。既定のままなら、87式支援砲と同じ持ち方になります。two_palm と銃床にはゲームバージョン 0.7.8 が必要です。";
    point_two_palm: "Left palm", "左掌", "左掌", "左手のひら";
    point_two_palm_help: "two_palm: where the left palm meets the gun's underside. Used before the support point.", "two_palm：左掌接触枪身下侧的位置，优先于支撑点使用。", "two_palm：左掌接觸槍身下側的位置，優先於支撐點使用。", "two_palm：左手のひらが銃の下面に触れる位置。支持点より先に使われます。";
    point_two_support: "Left hand", "左手", "左手", "左手";
    point_two_support_help: "two_support: the left hand's place under the gun.", "two_support：左手在枪身下方的位置。", "two_support：左手在槍身下方的位置。", "two_support：銃の下での左手の位置。";
    point_two_butt: "Butt", "枪托", "槍托", "銃床";
    point_two_butt_help: "two_butt: the middle of the butt. It moves the whole hold: a higher butt holds the gun lower, a butt further back holds it further forward.", "two_butt：枪托中心。它会移动整个持握：枪托越高，枪越低；枪托越靠后，枪越靠前。", "two_butt：槍托中心。它會移動整個持握：槍托越高，槍越低；槍托越靠後，槍越靠前。", "two_butt：銃床の中心。持ち方全体が動きます。高くすると銃は低く、後ろにすると前に出ます。";
    sounds_card: "SOUNDS", "音效", "音效", "サウンド";
    save_item_hover: "Write the changes into the mod", "将修改写入模组", "將修改寫入模組", "変更をMODに書き込みます";
    discard: "Discard changes", "放弃修改", "捨棄修改", "変更を破棄";
    restore: "Restore original", "恢复原始文件", "復原原始檔案", "オリジナルに戻す";
    restore_hover: "Put the file back as it was before your first save, or at your new default", "将文件恢复到首次保存之前的状态，或你设定的新默认值", "將檔案復原到首次儲存之前的狀態，或你設定的新預設值", "最初に保存する前の状態、または新しいデフォルトにファイルを戻します";
    overwrite_defaults: "Overwrite defaults", "覆盖默认值", "覆蓋預設值", "デフォルトを上書き";
    overwrite_hover: "Save your modified values as the new default for Restore original", "将修改后的数值保存为新的默认值，供“恢复原始文件”使用", "將修改後的數值儲存為新的預設值，供「復原原始檔案」使用", "変更した値を「オリジナルに戻す」で使う新しいデフォルトとして保存します";
    overwrite_warning: "This saves your modified values as the new default. From now on, Restore original brings back these values instead of the ones from before your edits. Settings marked “default” still use the game's own values.", "这会将你修改后的数值保存为新的默认值。今后“恢复原始文件”会恢复到这些数值，而不是修改前的数值。标记为“默认”的设置仍使用游戏自带的数值。", "這會將你修改後的數值儲存為新的預設值。今後「復原原始檔案」會復原到這些數值，而不是修改前的數值。標記為「預設」的設定仍使用遊戲內建的數值。", "変更した値を新しいデフォルトとして保存します。今後「オリジナルに戻す」では、編集前の値ではなくこの値に戻ります。「デフォルト」と表示される設定は、引き続きゲーム本来の値を使います。";
    restore_warning: "Your changes to this item are discarded, saved or not, and so are the sounds you added to it.", "你对此项目所做的修改（无论是否已保存）以及为它添加的音效都将被丢弃。", "你對此項目所做的修改（無論是否已儲存）以及為它加入的音效都將被捨棄。", "このアイテムへの変更は、保存済みかどうかに関係なく破棄され、追加したサウンドも削除されます。";
    cannot_be_undone: "This can't be undone.", "此操作无法撤销。", "此操作無法復原。", "この操作は元に戻せません。";
    edited_by_you: "edited by you", "已由你修改", "已由你修改", "編集済み";
    name_hint: "Name shown in the hangar", "机库中显示的名称", "機庫中顯示的名稱", "格納庫に表示される名前";
    about_hint: "One line for the hangar", "机库中显示的一行说明", "機庫中顯示的一行說明", "格納庫に表示される一行の説明";
    author: "Author", "作者", "作者", "作者";
    author_hint: "Who made the mod", "模组作者", "模組作者", "このMODの作者";
    author_hover: "For the whole mod. Saved into its mod.json.", "适用于整个模组，保存在其 mod.json 中。", "適用於整個模組，儲存在其 mod.json 中。", "MOD全体の設定です。mod.json に保存されます。";
    rounds_a_minute: "ROUNDS A MINUTE", "每分钟射速", "每分鐘射速", "毎分発射数";
    damage_per_shot: "DAMAGE PER SHOT", "单发伤害", "單發傷害", "1発のダメージ";
    damage_per_second: "DAMAGE PER SECOND", "每秒伤害", "每秒傷害", "毎秒ダメージ";
    balance_score: "BALANCE SCORE", "平衡评分", "平衡評分", "バランス評価";
    band_weak: "Weak", "偏弱", "偏弱", "弱い";
    band_stock: "Stock-like", "接近原版", "接近原版", "標準並み";
    band_strong: "Strong", "偏强", "偏強", "強い";
    band_very_strong: "Very strong", "很强", "很強", "とても強い";
    band_overpowered: "Overpowered", "过强", "過強", "強すぎる";
    score_help: "0 to 10. The game's own gun or shield of the same kind is 5. This is the manager's estimate, not a game number.", "0 到 10 分。游戏自带的同类枪或盾为 5 分。这是管理器的估算，并非游戏数值。", "0 到 10 分。遊戲內建的同類槍或盾為 5 分。這是管理器的估算，並非遊戲數值。", "0〜10。ゲーム標準の同じ種類の銃や盾が5です。マネージャーによる目安で、ゲームの数値ではありません。";
    reset: "Reset", "重置", "重設", "リセット";
    reset_hover: "Leave this to the game", "交给游戏决定", "交給遊戲決定", "ゲームの既定値に任せます";
    default_value: "default", "默认", "預設", "既定";
    outside_range: "Outside the allowed range", "超出允许范围", "超出允許範圍", "許可された範囲外です";
    rounds_a_minute_help: "Rounds a minute.", "每分钟发射的弹数。", "每分鐘發射的彈數。", "1分あたりの発射数。";
    input_unit: "Input unit", "输入单位", "輸入單位", "入力単位";
    input_unit_hover: "The unit you type the fire rate in. The file always holds rounds a second.", "输入射速时使用的单位。文件中始终以每秒发数保存。", "輸入射速時使用的單位。檔案中一律以每秒發數儲存。", "発射速度を入力する単位です。ファイルには常に毎秒の値が保存されます。";
    per_second: "per second", "每秒", "每秒", "毎秒";
    held_with: "Held with", "持握方式", "持握方式", "持ち方";
    one_hand: "One hand", "单手", "單手", "片手";
    two_hands: "Two hands", "双手", "雙手", "両手";
    two_hand_note: "Scope on the right mouse button. Numbers you haven't set take the two-handed defaults.", "右键开镜。未设置的数值采用双手武器默认值。", "右鍵開鏡。未設定的數值採用雙手武器預設值。", "右クリックでスコープ。未設定の値は両手持ちの既定値になります。";
    one_hand_note: "Numbers you haven't set take the one-handed defaults.", "未设置的数值采用单手武器默认值。", "未設定的數值採用單手武器預設值。", "未設定の値は片手持ちの既定値になります。";
    no_second_hand: "This mod doesn't say where the left hand and the shoulder butt go. Check how it looks in the game.", "此模组未指定左手和枪托抵肩的位置。请在游戏中检查外观。", "此模組未指定左手和槍托抵肩的位置。請在遊戲中檢查外觀。", "このMODは左手と銃床の位置を指定していません。ゲーム内で見た目を確認してください。";
    fire_selector: "Fire selector", "射击模式", "射擊模式", "射撃モード";
    fire_selector_help: "The positions the gun's fire selector has.", "枪械快慢机可用的档位。", "槍械快慢機可用的檔位。", "銃のセレクターで選べるモード。";
    alternate_fire: "Alternate fire", "副武器开火", "副武器開火", "副兵装射撃";
    alternate_fire_help: "Alternate fire on G. The game gives it to a gun only while points.muzzle2 is in its file. It fires from that point.", "按 G 发射的副武器。只有文件中存在 points.muzzle2 时游戏才会赋予它。炮弹从该点射出。", "按 G 發射的副武器。只有檔案中存在 points.muzzle2 時遊戲才會賦予它。砲彈從該點射出。", "G キーで切り替える副兵装。ファイルに points.muzzle2 があるときだけゲームが付与します。弾はその点から発射されます。";
    alternate_fire_point: "Alternate fire point", "副武器发射点", "副武器發射點", "副兵装の発射点";
    alternate_fire_point_help: "Where alternate fire shoots from, in the gun's own frame. It starts at the main muzzle.", "副武器的射出位置，使用枪械自身坐标系。初始位于主炮口。", "副武器的射出位置，使用槍械自身座標系。初始位於主砲口。", "副兵装が発射される位置（銃自身の座標）。最初は主砲口にあります。";
    scope_zoom: "Scope zoom", "瞄准镜倍率", "瞄準鏡倍率", "スコープ倍率";
    scope_help: "1 to 4 zoom levels, 2 to 30. Z steps through them.", "1 到 4 档倍率，每档 2 到 30。按 Z 切换。", "1 到 4 段倍率，每段 2 到 30。按 Z 切換。", "倍率は1～4段階、各2～30。Zキーで切り替えます。";
    remove: "Remove", "移除", "移除", "削除";
    add_level: "Add level", "添加档位", "新增段位", "段階を追加";
    sound_fire: "Fire", "开火", "開火", "射撃";
    sound_fire_help: "Heard once a shot.", "每次射击播放一次。", "每次射擊播放一次。", "1発ごとに1回鳴ります。";
    sound_reload: "Reload", "装填", "裝填", "リロード";
    sound_reload_help: "Heard as the magazine change starts.", "开始更换弹匣时播放。", "開始更換彈匣時播放。", "マガジン交換の開始時に鳴ります。";
    games_own: "Game's own", "游戏默认", "遊戲預設", "ゲーム標準";
    copied_on_save: "\nCopied into the mod when you save.", "\n保存时复制到模组中。", "\n儲存時複製到模組中。", "\n保存時にMODへコピーされます。";
    choose_file: "Choose file…", "选择文件…", "選擇檔案…", "ファイル選択…";
    choose_file_hover: "An .ogg, .wav or .mp3 of your own", "你自己的 .ogg、.wav 或 .mp3 文件", "你自己的 .ogg、.wav 或 .mp3 檔案", "手持ちの .ogg、.wav、.mp3";
    sounds_note_own: "A file you choose is checked, then copied into the mod when you save.", "你选择的文件会先经过检查，保存时复制到模组中。", "你選擇的檔案會先經過檢查，儲存時複製到模組中。", "選んだファイルは確認後、保存時にMODへコピーされます。";
    sounds_note: "The menu has the game's sounds that the modding kit names. A file you choose is checked, then copied into the mod when you save.", "菜单中列出的是模组工具包里提到的游戏音效。你选择的文件会先经过检查，保存时复制到模组中。", "選單中列出的是模組工具包裡提到的遊戲音效。你選擇的檔案會先經過檢查，儲存時複製到模組中。", "メニューにはモッディングキットに記載されたゲーム内の音があります。選んだファイルは確認後、保存時にMODへコピーされます。";
    style: "Style", "类型", "類型", "タイプ";
    style_help: "plates: reactive plates fire when a block would break.\nedged: the bash cuts.", "反应装甲：格挡即将被击破时触发反应装甲板。\n刃缘：盾击带有切割效果。", "反應裝甲：格擋即將被擊破時觸發反應裝甲板。\n刃緣：盾擊帶有切割效果。", "リアクティブ装甲：ガードが破られそうになると装甲板が作動します。\n刃付き：シールドバッシュが斬撃になります。";
    style_plates: "plates", "反应装甲", "反應裝甲", "リアクティブ装甲";
    style_edged: "edged", "刃缘", "刃緣", "刃付き";
    plates: "Plates", "装甲板数", "裝甲板數", "装甲板の数";
    plates_help: "Charges. Only for the plates style.", "可用次数。仅用于反应装甲类型。", "可用次數。僅用於反應裝甲類型。", "使用回数。リアクティブ装甲タイプのみ。";
    block_lift: "Block lift", "格挡抬高", "格擋抬高", "ガード時の持ち上げ";
    block_lift_help: "Metres the block pose lifts the shield. The Jian's is 1.4.", "格挡姿势将盾牌抬高的米数。Jian 的值为 1.4。", "格擋姿勢將盾牌抬高的公尺數。Jian 的值為 1.4。", "ガード姿勢でシールドを持ち上げる高さ（メートル）。Jian は 1.4。";

    // The gun's numbers.
    stat_rate: "Fire rate", "射速", "射速", "発射速度";
    stat_rate_help: "Rounds a second.", "每秒发射的弹数。", "每秒發射的彈數。", "1秒あたりの発射数。";
    stat_damage: "Damage", "伤害", "傷害", "ダメージ";
    stat_damage_help: "Damage of each projectile.", "每个弹丸的伤害。", "每個彈丸的傷害。", "弾1発ごとのダメージ。";
    stat_pellets: "Pellets", "弹丸数", "彈丸數", "ペレット数";
    stat_pellets_help: "Projectiles in each shot, for a shotgun. A shot uses one round.", "每次射击的弹丸数，用于霰弹枪。每次射击消耗一发弹药。", "每次射擊的彈丸數，用於霰彈槍。每次射擊消耗一發彈藥。", "1射ごとの弾数（ショットガン用）。1射で弾薬を1発使います。";
    stat_spread: "Spread", "散布", "散佈", "集弾の広がり";
    stat_spread_help: "The cone of a single round, in radians. Two hands: the cone on AUTO.", "单发弹的散布锥角（弧度）。双手武器：AUTO 时的锥角。", "單發彈的散佈錐角（弧度）。雙手武器：AUTO 時的錐角。", "単発時の拡散角（ラジアン）。両手持ちでは AUTO 時の角度。";
    stat_speed: "Round speed", "弹速", "彈速", "弾速";
    stat_speed_help: "Metres a second. A round lasts 2.2 seconds, so a slow one doesn't go far.", "米/秒。子弹存在 2.2 秒，慢速弹飞不远。", "公尺/秒。子彈存在 2.2 秒，慢速彈飛不遠。", "メートル毎秒。弾は2.2秒で消えるため、遅いと遠くまで届きません。";
    stat_penetration: "Penetration", "穿透", "穿透", "貫通";
    stat_penetration_help: "Above 0 the round goes through what it hits and on to the next, until it's spent.", "大于 0 时子弹会穿过命中物并继续击中下一个目标，直到耗尽。", "大於 0 時子彈會穿過命中物並繼續擊中下一個目標，直到耗盡。", "0より大きいと弾は命中した物を貫き、力尽きるまで次の目標に向かいます。";
    stat_magazine: "Magazine", "弹匣容量", "彈匣容量", "装弾数";
    stat_magazine_help: "Rounds in a magazine.", "每个弹匣的弹数。", "每個彈匣的彈數。", "マガジン1本の弾数。";
    stat_reload: "Reload time", "装填时间", "裝填時間", "リロード時間";
    stat_reload_help: "Seconds to change a magazine.", "更换弹匣所需秒数。", "更換彈匣所需秒數。", "マガジン交換にかかる秒数。";
    stat_spares: "Spare magazines", "备用弹匣", "備用彈匣", "予備マガジン";
    stat_spares_help: "Spare magazines on each hip. One gun in hand uses both hips'.", "每侧腰部的备用弹匣数。单持一把枪时两侧都可使用。", "每側腰部的備用彈匣數。單持一把槍時兩側都可使用。", "左右の腰それぞれの予備数。銃を1丁だけ持つ場合は両側を使います。";
    stat_sway: "Sway", "晃动", "晃動", "照準の揺れ";
    stat_sway_help: "Degrees the aim wanders.", "瞄准漂移的角度。", "瞄準飄移的角度。", "照準がふらつく角度（度）。";
    stat_kick: "Kick", "后坐力", "後座力", "反動";
    stat_kick_help: "How hard it kicks the view and the arm. It doesn't move your aim.", "对视角和手臂的后坐力度，不会移动瞄准点。", "對視角和手臂的後座力道，不會移動瞄準點。", "視点と腕に伝わる反動の強さ。照準は動きません。";
    stat_bloom_rounds: "Bloom rounds", "扩散发数", "擴散發數", "最大拡散までの弾数";
    stat_bloom_rounds_help: "Rounds of held fire until the cone is at its widest.", "持续射击多少发后散布达到最大。", "持續射擊多少發後散佈達到最大。", "撃ち続けて拡散が最大になるまでの弾数。";
    stat_bloom: "Bloom", "扩散倍率", "擴散倍率", "最大拡散の倍率";
    stat_bloom_help: "How wide that is: this many times the spread.", "最大散布为基础散布的多少倍。", "最大散佈為基礎散佈的多少倍。", "最大時の広がりを、基本の拡散の何倍にするか。";

    // Dialogs, messages and errors.
    choose_sound: "Choose a sound", "选择音效", "選擇音效", "音声ファイルを選択";
    sound_filter: "Sound (.ogg, .wav, .mp3)", "音频 (.ogg, .wav, .mp3)", "音訊 (.ogg, .wav, .mp3)", "音声 (.ogg, .wav, .mp3)";
    choose_pilots_dialog: "Choose the folder your pilot models are in", "选择存放驾驶员模型的文件夹", "選擇存放駕駛員模型的資料夾", "パイロットのモデルがあるフォルダーを選択";
    choose_game_dialog: "Choose the Never Die in Vain folder", "选择 Never Die in Vain 文件夹", "選擇 Never Die in Vain 資料夾", "Never Die in Vain のフォルダーを選択";
    close_before_background: "Close the game before saving a pilot's background.", "保存驾驶员背景设定前请先关闭游戏。", "儲存駕駛員背景設定前請先關閉遊戲。", "背景設定を保存する前にゲームを閉じてください。";
    close_before_mod: "Close the game before changing a mod.", "修改模组前请先关闭游戏。", "修改模組前請先關閉遊戲。", "MODを変更する前にゲームを閉じてください。";
    close_before_pilots: "Close the game before switching custom pilots.", "切换自定义驾驶员前请先关闭游戏。", "切換自訂駕駛員前請先關閉遊戲。", "カスタムパイロットを切り替える前にゲームを閉じてください。";
    close_before_delete: "Close the game before deleting.", "删除前请先关闭游戏。", "刪除前請先關閉遊戲。", "削除する前にゲームを閉じてください。";
    read_again: "It has been read again.", "已重新读取。", "已重新讀取。", "読み直しました。";
    games_own_folder: "That is the game's own folder. Keep your models somewhere else.", "那是游戏自己的文件夹。请把模型放在别处。", "那是遊戲自己的資料夾。請把模型放在別處。", "それはゲーム自身のフォルダーです。モデルは別の場所に置いてください。";
    profiles_not_read: "The mod profiles could not be read, so the mods folder was not changed.", "无法读取模组配置档，因此未改动模组文件夹。", "無法讀取模組設定檔，因此未變更模組資料夾。", "MODプロファイルを読み込めなかったため、MODフォルダーは変更していません。";
    running_no_launch: "The game is running, so the mods folder was not changed and nothing was launched. Close the game first; waiting updates are deployed when it exits.", "游戏正在运行，因此未改动模组文件夹，也未启动任何程序。请先关闭游戏；等待中的更新会在游戏退出后部署。", "遊戲執行中，因此未變更模組資料夾，也未啟動任何程式。請先關閉遊戲；等待中的更新會在遊戲結束後部署。", "ゲームが実行中のため、MODフォルダーは変更せず、何も起動していません。先にゲームを閉じてください。待機中の更新はゲーム終了後に配置されます。";
    game_started: "Game started.", "游戏已启动。", "遊戲已啟動。", "ゲームを起動しました。";
    update_waiting: "update waiting: the game is running", "有更新等待中：游戏正在运行", "有更新等待中：遊戲執行中", "更新待機中：ゲームが実行中です";
    link_source_not_folder: "source is not a folder", "源不是文件夹", "來源不是資料夾", "元がフォルダーではありません";
    link_source_not_file: "source is not a file", "源不是文件", "來源不是檔案", "元がファイルではありません";
    link_not_junction: "not a folder or junction", "不是文件夹或目录联接", "不是資料夾或目錄連接", "フォルダーでもジャンクションでもありません";
    link_not_plain_file: "not a plain file", "不是普通文件", "不是一般檔案", "通常のファイルではありません";
    link_not_copy: "is a link, not a copy", "是链接，而不是副本", "是連結，而不是副本", "コピーではなくリンクです";
    no_longer_ours: "no longer ours, left in place", "已不归本管理器管理，保留原处", "已不屬本管理器管理，保留原處", "管理対象ではなくなったため、そのままにしました";
    refuse_reserved: "reserved by the game", "该名称由游戏保留", "該名稱由遊戲保留", "ゲームが予約している名前です";
    refuse_name_taken: "a different entry with this name already exists in mods/", "mods/ 中已有同名的其他项目", "mods/ 中已有同名的其他項目", "mods/ に同じ名前の別の項目があります";
    refuse_replaced: "the entry in mods/ was replaced by something else", "mods/ 中的项目已被其他内容替换", "mods/ 中的項目已被其他內容取代", "mods/ 内の項目が別のものに置き換えられています";
    refuse_appeared: "something appeared at this name in mods/", "mods/ 中该名称处出现了其他内容", "mods/ 中該名稱處出現了其他內容", "mods/ にこの名前のものが現れました";
    no_mod_json_folder: "no mod.json in the folder", "文件夹中没有 mod.json", "資料夾中沒有 mod.json", "フォルダーに mod.json がありません";
    expected_zip: "expected a .zip or a folder", "需要 .zip 或文件夹", "需要 .zip 或資料夾", ".zip かフォルダーが必要です";
    no_mod_json_zip: "no mod.json at the zip's root", "zip 根目录中没有 mod.json", "zip 根目錄中沒有 mod.json", "zipの直下に mod.json がありません";
    not_in_the_mods_folder: "not in the mods folder", "不在模组文件夹中", "不在模組資料夾中", "MODフォルダー内にありません";
    mod_name_empty: "name is empty", "名称为空", "名稱為空", "名前が空です";
    not_json_object: "the file is not a JSON object", "文件不是 JSON 对象", "檔案不是 JSON 物件", "ファイルがJSONオブジェクトではありません";
    not_sound_type: "it is not an .ogg, .wav or .mp3 file", "它不是 .ogg、.wav 或 .mp3 文件", "它不是 .ogg、.wav 或 .mp3 檔案", ".ogg、.wav、.mp3 のいずれでもありません";
    damaged_audio: "it is damaged, or not audio at all", "文件已损坏或根本不是音频", "檔案已損毀或根本不是音訊", "壊れているか、音声ファイルではありません";
    no_audio: "no audio in it", "其中没有音频", "其中沒有音訊", "音声が入っていません";
    bad_codec: "the game can't play its codec (an .ogg must be Vorbis, not Opus)", "游戏无法播放其编码（.ogg 必须是 Vorbis，不能是 Opus）", "遊戲無法播放其編碼（.ogg 必須是 Vorbis，不能是 Opus）", "ゲームが再生できないコーデックです（.ogg は Opus ではなく Vorbis にしてください）";
    game_not_found: "NDIV game folder not found", "未找到 NDIV 游戏文件夹", "找不到 NDIV 遊戲資料夾", "NDIV のゲームフォルダーが見つかりません";

    // Contact sheets: window, queue and poster.
    contact_sheet: "Contact sheet", "联系表", "聯絡表", "コンタクトシート";
    generate_contact_sheet: "Generate Contact Sheet", "生成联系表", "產生聯絡表", "コンタクトシートを生成";
    generate_contact_sheet_hover: "Generate a 360° contact sheet of the model in its rest pose, then preview it before saving", "生成模型静止姿势的 360° 联系表，并在保存前预览", "產生模型靜止姿勢的 360° 聯絡表，並在儲存前預覽", "モデルをレストポーズのまま 360° コンタクトシートにし、保存前にプレビューします";
    sheet_save_jpg: "Save JPG…", "保存 JPG…", "儲存 JPG…", "JPG を保存…";
    sheet_queue: "QUEUE", "队列", "佇列", "キュー";
    sheet_no_sheet: "No contact sheet yet.", "还没有联系表。", "還沒有聯絡表。", "コンタクトシートはまだありません。";
    sheet_no_sheet_hint: "Right-click a pilot or a Mod Editor item, then choose Generate Contact Sheet to preview it.", "右键点击驾驶员或模组编辑器中的物品，然后选择“生成联系表”进行预览。", "右鍵點擊駕駛員或模組編輯器中的物品，然後選擇「產生聯絡表」進行預覽。", "パイロットまたはMODエディターのアイテムを右クリックして「コンタクトシートを生成」を選ぶとプレビューできます。";
    sheet_queue_empty: "Nothing is queued.", "队列中没有项目。", "佇列中沒有項目。", "キューは空です。";
    sheet_clear_finished: "Clear finished", "清除已完成", "清除已完成", "完了分を消去";
    sheet_remove: "Remove", "移除", "移除", "削除";
    sheet_retry: "Retry", "重试", "重試", "再試行";
    sheet_cancel: "Cancel", "取消", "取消", "キャンセル";
    sheet_cancelled: "Cancelled", "已取消", "已取消", "キャンセル済み";
    sheet_finished: "Ready", "已完成", "已完成", "完了";
    sheet_queued: "Queued", "排队中", "排隊中", "待機中";
    sheet_loading_model: "Loading the model…", "正在加载模型…", "正在載入模型…", "モデルを読み込み中…";
    sheet_compositing: "Laying out the sheet…", "正在排版…", "正在排版…", "シートをレイアウト中…";
    sheet_cancelling: "Cancelling…", "正在取消…", "正在取消…", "キャンセル中…";
    sheet_library_empty: "the animation library has no clips", "动画库中没有片段", "動畫庫中沒有片段", "アニメーションライブラリにクリップがありません";
    sheet_incompatible: "this pilot is not skinned to the shared pilot skeleton, so in-game clips cannot be applied", "此驾驶员未绑定到共用的驾驶员骨架，因此无法应用游戏内片段", "此駕駛員未綁定到共用的駕駛員骨架，因此無法套用遊戲內片段", "このパイロットは共通のパイロットスケルトンに割り当てられていないため、ゲーム内クリップを適用できません";
    sheet_missing_clip: "this model no longer has that animation clip", "此模型已没有该动画片段", "此模型已沒有該動畫片段", "このモデルにはそのアニメーションクリップがありません";
    sheet_export_title: "Save contact sheet as JPG", "保存联系表为 JPG", "儲存聯絡表為 JPG", "コンタクトシートを JPG として保存";
    sheet_no_gpu: "The graphics device is unavailable, so contact sheets cannot be generated right now.", "图形设备不可用，目前无法生成联系表。", "圖形裝置無法使用，目前無法產生聯絡表。", "グラフィックデバイスを利用できないため、現在はコンタクトシートを作成できません。";
    sheet_worker_stopped: "The contact sheet worker stopped unexpectedly.", "联系表生成线程意外停止。", "聯絡表產生執行緒意外停止。", "コンタクトシートの処理が予期せず停止しました。";
    sheet_stale: "The model changed since this sheet was made. Generate it again, then save it to update the file.", "生成此联系表后模型已更改。请重新生成并保存以更新文件。", "產生此聯絡表後模型已變更。請重新產生並儲存以更新檔案。", "このシートを作成した後にモデルが変更されました。もう一度作成して保存すると更新されます。";
    sheet_kicker: "CONTACT SHEET", "模型联系表", "模型聯絡表", "コンタクトシート";
    sheet_triangles: "Triangles", "三角形", "三角形", "三角形";
    sheet_vertices: "Vertices", "顶点", "頂點", "頂点";
    sheet_materials: "Materials", "材质", "材質", "マテリアル";
    sheet_textures: "Textures", "贴图", "貼圖", "テクスチャ";
    sheet_dimensions: "Dimensions", "尺寸", "尺寸", "サイズ";
    sheet_file: "File size", "文件大小", "檔案大小", "ファイルサイズ";
    sheet_rendered: "rendered", "渲染面数", "渲染面數", "描画ポリゴン";
    sheet_source_vertices: "source vertices", "源模型顶点", "來源模型頂點", "元の頂点数";
    sheet_model_units: "model units", "模型单位", "模型單位", "モデル単位";
    sheet_generated_by: "Generated by NDIV Mod Manager", "由 NDIV Mod Manager 生成", "由 NDIV Mod Manager 產生", "NDIV Mod Manager で作成";
}

filled! {
    tab_localizations(on: usize, n: usize): "Localizations ({on}/{n})", "本地化 ({on}/{n})", "在地化 ({on}/{n})", "翻訳 ({on}/{n})";
    old_game_translations(v: &str, since: &str): "The game is {v}. Translations need {since} or newer.", "游戏版本为 {v}。翻译需要 {since} 或更新版本。", "遊戲版本為 {v}。翻譯需要 {since} 或更新版本。", "ゲームは {v} です。翻訳には {since} 以降が必要です。";
    delete_translations_q(n: usize): "Delete {n} translations?", "删除 {n} 个翻译文件？", "刪除 {n} 個翻譯檔？", "翻訳ファイルを {n} 件削除しますか？";
    delete_translations_menu(n: usize): "Delete {n} translations…", "删除 {n} 个翻译文件…", "刪除 {n} 個翻譯檔…", "翻訳ファイルを {n} 件削除…";
    translations_in(n: usize): "Translations added to the game: {n}.", "已加入游戏的翻译：{n} 个。", "已加入遊戲的翻譯：{n} 個。", "ゲームに入れた翻訳：{n} 件。";
    translations_out(n: usize): "Translations taken out of the game: {n}.", "已从游戏中移出的翻译：{n} 个。", "已從遊戲中移出的翻譯：{n} 個。", "ゲームから外した翻訳：{n} 件。";
    deleted_translations(n: usize): "Translations deleted: {n}.", "已删除翻译：{n} 个。", "已刪除翻譯：{n} 個。", "削除した翻訳：{n} 件。";
    added_translation(name: &str): "Added {name}. Tick it to use it.", "已添加 {name}。勾选后即可使用。", "已新增 {name}。勾選後即可使用。", "{name} を追加しました。使うにはチェックを入れてください。";
    updated_translation(name: &str): "Updated {name}.", "已更新 {name}。", "已更新 {name}。", "{name} を更新しました。";
    not_a_po(path: &dyn Display): "{path}: not a .po file", "{path}：不是 .po 文件", "{path}：不是 .po 檔案", "{path}：.po ファイルではありません";
    translation_in_both(name: &str): "{name} in the game differs from the one in your translations folder; rename or remove one", "游戏中的 {name} 与翻译文件夹中的不同，请重命名或删除其中一个", "遊戲中的 {name} 與翻譯資料夾中的不同，請重新命名或刪除其中一個", "ゲーム内の {name} は翻訳フォルダーのものと内容が違います。どちらかの名前を変えるか削除してください";
    version_hover(dir: &dyn Display, file: &str): "{dir}\nGame version read from {file}", "{dir}\n游戏版本读取自 {file}", "{dir}\n遊戲版本讀取自 {file}", "{dir}\nゲームバージョンは {file} から取得";
    tab_mods(n: usize): "Mods ({n})", "模组 ({n})", "模組 ({n})", "MOD ({n})";
    tab_pilots(on: usize, n: usize): "Custom Pilots ({on}/{n})", "自定义驾驶员 ({on}/{n})", "自訂駕駛員 ({on}/{n})", "カスタムパイロット ({on}/{n})";
    game_version_is(version: &str): "Game version {version}", "游戏版本 {version}", "遊戲版本 {version}", "ゲームバージョン {version}";
    manager_version(version: &str): "Mod manager {version}", "模组管理器 {version}", "模組管理器 {version}", "MODマネージャー {version}";
    delete_one(name: &str): "Delete {name}?", "删除 {name}？", "刪除 {name}？", "{name} を削除しますか？";
    delete_mods_q(n: usize): "Delete {n} mods?", "删除 {n} 个模组？", "刪除 {n} 個模組？", "{n} 個のMODを削除しますか？";
    delete_pilots_q(n: usize): "Delete {n} pilots?", "删除 {n} 名驾驶员？", "刪除 {n} 名駕駛員？", "{n} 人のパイロットを削除しますか？";
    delete_mods_menu(n: usize): "Delete {n} mods…", "删除 {n} 个模组…", "刪除 {n} 個模組…", "{n} 個のMODを削除…";
    delete_pilots_menu(n: usize): "Delete {n} pilots…", "删除 {n} 名驾驶员…", "刪除 {n} 名駕駛員…", "{n} 人のパイロットを削除…";
    file_conflicts(n: usize, s: &str): "⚠ {n} file conflict{s}", "⚠ {n} 个文件冲突", "⚠ {n} 個檔案衝突", "⚠ ファイル競合 {n} 件";
    in_mods_folder(n: usize): "{n} in the game's mods folder", "游戏模组文件夹中有 {n} 个", "遊戲模組資料夾中有 {n} 個", "ゲームのMODフォルダーに {n} 件";
    updates_waiting(n: usize): "{n} update(s) waiting", "{n} 个更新等待中", "{n} 個更新等待中", "更新待ち {n} 件";
    selected(n: usize): "{n} selected", "已选 {n} 项", "已選 {n} 項", "{n} 件選択中";
    mod_hover(description: &str, id: &str, version: &str, game: &str): "{description}\n\nid: {id}   version: {version}   made for game version: {game}", "{description}\n\nid：{id}   版本：{version}   适用游戏版本：{game}", "{description}\n\nid：{id}   版本：{version}   適用遊戲版本：{game}", "{description}\n\nid：{id}   バージョン：{version}   対応ゲームバージョン：{game}";
    linked_count(n: usize): "{n} linked", "已链接 {n} 个", "已連結 {n} 個", "{n} 件リンク中";
    lower_wins(path: &str): "{path}\nThe mod lower in the game's MODS list wins this file.", "{path}\n游戏 MODS 列表中靠下的模组决定此文件。", "{path}\n遊戲 MODS 清單中較下方的模組決定此檔案。", "{path}\nゲームの MODS 一覧で下にあるMODのファイルが使われます。";
    rename_title(name: &str): "Rename {name}", "重命名 {name}", "重新命名 {name}", "{name} の名前を変更";
    delete_profile_q(name: &str): "Delete the profile {name}?", "删除配置档 {name}？", "刪除設定檔 {name}？", "プロファイル {name} を削除しますか？";
    cant_show_model(why: &str): "Can't show this model: {why}", "无法显示此模型：{why}", "無法顯示此模型：{why}", "このモデルを表示できません：{why}";
    limit_rate(min: f64, max: f64, all: f64): "The game's limit: the range is {min} to {max}, and pellets times rate can't pass {all}.", "游戏限制：范围为 {min} 到 {max}，且弹丸数 × 射速不能超过 {all}。", "遊戲限制：範圍為 {min} 到 {max}，且彈丸數 × 射速不能超過 {all}。", "ゲームの制限：範囲は {min}～{max} で、ペレット数×発射速度は {all} を超えられません。";
    limit_rpm(min: f64, max: f64, all: f64): "The game's limit: the range is {min} to {max}, and pellets times rate can't pass {all}.", "游戏限制：范围为 {min} 到 {max}，且弹丸数 × 射速不能超过 {all}。", "遊戲限制：範圍為 {min} 到 {max}，且彈丸數 × 射速不能超過 {all}。", "ゲームの制限：範囲は {min}～{max} で、ペレット数×発射速度は {all} を超えられません。";
    plates_range(min: i64, max: i64): "Charges, {min} to {max}. Only for the plates style.", "可用次数，{min} 到 {max}。仅用于反应装甲类型。", "可用次數，{min} 到 {max}。僅用於反應裝甲類型。", "使用回数（{min}～{max}）。リアクティブ装甲タイプのみ。";
    no_kit(path: &dyn Display): "Couldn't read the modding kit's limits from {path}. Nothing here is checked, so a value may be outside the game's range.", "无法从 {path} 读取模组工具包的限制。此处的数值未经检查，可能超出游戏允许的范围。", "無法從 {path} 讀取模組工具包的限制。此處的數值未經檢查，可能超出遊戲允許的範圍。", "{path} からモッディングキットの制限を読み込めませんでした。値は確認されないため、ゲームの範囲外になる可能性があります。";
    stat_help(help: &str, min: f64, max: f64, default: f64): "{help}\n{min} to {max}. The game's own: {default}.", "{help}\n范围 {min} 到 {max}。游戏默认：{default}。", "{help}\n範圍 {min} 到 {max}。遊戲預設：{default}。", "{help}\n範囲 {min}～{max}。ゲーム標準：{default}。";
    uses(value: &str): "uses {value}", "实际 {value}", "實際 {value}", "実際 {value}";
    old_game(version: &str, since: &str): "The game is {version}. Pellets, round speed, reload, sounds, scope and the handling numbers need {since} or newer.", "当前游戏为 {version}。弹丸数、弹速、装填、音效、瞄准镜和操控数值需要 {since} 或更新版本。", "目前遊戲為 {version}。彈丸數、彈速、裝填、音效、瞄準鏡和操控數值需要 {since} 或更新版本。", "ゲームは {version} です。ペレット数、弾速、リロード、サウンド、スコープ、操作性の値には {since} 以降が必要です。";
    rolled_back(names: &str): "Rolled back an unfinished change: {names}", "已回滚未完成的更改：{names}", "已回復未完成的變更：{names}", "未完了の変更を取り消しました：{names}";
    profile_applied(name: &str, on: usize, s: &str): "Profile {name}: {on} mod{s} ticked. Launch applies it.", "配置档 {name}：已勾选 {on} 个模组。启动时应用。", "設定檔 {name}：已勾選 {on} 個模組。啟動時套用。", "プロファイル {name}：MOD {on} 件にチェック。起動時に適用されます。";
    refreshed(mods: usize, linked: usize, pilots: usize): "Refreshed: {mods} mods, {linked} linked, {pilots} pilots.", "已刷新：{mods} 个模组，{linked} 个已链接，{pilots} 名驾驶员。", "已重新整理：{mods} 個模組，{linked} 個已連結，{pilots} 名駕駛員。", "更新しました：MOD {mods} 件、リンク {linked} 件、パイロット {pilots} 人。";
    saved_background(name: &str): "Saved the background of {name}.", "已保存 {name} 的背景设定。", "已儲存 {name} 的背景設定。", "{name} の背景設定を保存しました。";
    not_in_folder_now(id: &str): "{id} is not in the mods folder right now", "{id} 目前不在模组文件夹中", "{id} 目前不在模組資料夾中", "{id} は現在MODフォルダーにありません";
    saved_item(what: &str, name: &str): "Saved {what} in {name}.", "已在 {name} 中保存 {what}。", "已在 {name} 中儲存 {what}。", "{name} の {what} を保存しました。";
    restore_item_q(name: &str): "Restore the original {name}?", "要恢复 {name} 的原始文件吗？", "要復原 {name} 的原始檔案嗎？", "{name} をオリジナルに戻しますか？";
    overwrite_q(name: &str): "Overwrite the defaults for {name}?", "要覆盖 {name} 的默认值吗？", "要覆蓋 {name} 的預設值嗎？", "{name} のデフォルトを上書きしますか？";
    defaults_overwritten(what: &str): "Saved the current values of {what} as its new default.", "已将 {what} 的当前数值保存为新的默认值。", "已將 {what} 的目前數值儲存為新的預設值。", "{what} の現在の値を新しいデフォルトとして保存しました。";
    restored_item(what: &str, name: &str): "Restored {what} in {name}.", "已在 {name} 中恢复 {what}。", "已在 {name} 中復原 {what}。", "{name} の {what} を元に戻しました。";
    saved_author(name: &str): "Saved the author in {name}.", "已保存 {name} 的作者。", "已儲存 {name} 的作者。", "{name} の作者を保存しました。";
    item_and_author(id: &str): "{id} and the author", "{id} 和作者", "{id} 和作者", "{id} と作者";
    sound_refused(name: &str, why: &str): "{name} was not added: {why}.", "未添加 {name}：{why}。", "未加入 {name}：{why}。", "{name} は追加されませんでした：{why}。";
    sound_added(name: &str, seconds: f64): "{name} ({seconds:.1} s) is added to the mod when you save.", "{name}（{seconds:.1} 秒）将在保存时添加到模组。", "{name}（{seconds:.1} 秒）將在儲存時加入模組。", "{name}（{seconds:.1} 秒）は保存時にMODに追加されます。";
    pilot_in(name: &str): "Pilot {name} is in the game.", "驾驶员 {name} 已加入游戏。", "駕駛員 {name} 已加入遊戲。", "パイロット {name} をゲームに入れました。";
    pilot_out(name: &str): "Pilot {name} is out of the game.", "驾驶员 {name} 已从游戏中移出。", "駕駛員 {name} 已從遊戲中移出。", "パイロット {name} をゲームから外しました。";
    pilots_in(n: usize): "{n} pilots are in the game.", "{n} 名驾驶员已加入游戏。", "{n} 名駕駛員已加入遊戲。", "{n} 人のパイロットをゲームに入れました。";
    pilots_out(n: usize): "{n} pilots are out of the game.", "{n} 名驾驶员已从游戏中移出。", "{n} 名駕駛員已從遊戲中移出。", "{n} 人のパイロットをゲームから外しました。";
    mod_not_deleted(name: &str, why: &str): "{name}: {why}. The mod was not deleted.", "{name}：{why}。模组未删除。", "{name}：{why}。模組未刪除。", "{name}：{why}。MODは削除していません。";
    deleted_mods(n: usize, s: &str): "Deleted {n} mod{s}.", "已删除 {n} 个模组。", "已刪除 {n} 個模組。", "MODを {n} 件削除しました。";
    deleted_pilots(n: usize, s: &str): "Deleted {n} pilot{s}.", "已删除 {n} 名驾驶员。", "已刪除 {n} 名駕駛員。", "パイロットを {n} 人削除しました。";
    source_missing(id: &str): "{id}: source missing from the mods folder, its link was left as it is", "{id}：模组文件夹中缺少源文件，链接保持原样", "{id}：模組資料夾中缺少來源檔案，連結維持原狀", "{id}：MODフォルダーに元ファイルがないため、リンクはそのままにしました";
    build_deployed(id: &str): "{id}: new build deployed", "{id}：已部署新构建", "{id}：已部署新建置", "{id}：新しいビルドを配置しました";
    no_longer_there(what: &str): "{what} is no longer there", "{what} 已不存在", "{what} 已不存在", "{what} はもうありません";
    explorer_failed(why: &str): "Could not open Explorer: {why}", "无法打开资源管理器：{why}", "無法開啟檔案總管：{why}", "エクスプローラーを開けませんでした：{why}";
    added_pilot(name: &str): "Added pilot {name}. Tick it to use it.", "已添加驾驶员 {name}。勾选后即可使用。", "已新增駕駛員 {name}。勾選後即可使用。", "パイロット {name} を追加しました。使うにはチェックを入れてください。";
    added_mod(name: &str): "Added {name}. Tick it, press Launch, then tick it once in the game's MODS menu.", "已添加 {name}。勾选它并按“启动游戏”，然后在游戏的 MODS 菜单中勾选一次。", "已新增 {name}。勾選它並按「啟動遊戲」，然後在遊戲的 MODS 選單中勾選一次。", "{name} を追加しました。チェックして「ゲーム起動」を押し、ゲームの MODS メニューで一度チェックしてください。";
    new_mod(id: &str): "New mod {id}. Tick it, press Launch, then tick it once in the game's MODS menu and restart the game.", "新模组 {id}。勾选它并按“启动游戏”，然后在游戏的 MODS 菜单中勾选一次并重启游戏。", "新模組 {id}。勾選它並按「啟動遊戲」，然後在遊戲的 MODS 選單中勾選一次並重新啟動遊戲。", "新しいMOD {id}。チェックして「ゲーム起動」を押し、ゲームの MODS メニューで一度チェックしてゲームを再起動してください。";
    mods_folder_now(path: &dyn Display): "Mods folder is now {path}. The next deploy moves the links over.", "模组文件夹现为 {path}。下次部署时链接会一并迁移。", "模組資料夾現為 {path}。下次部署時連結會一併移轉。", "MODフォルダーを {path} にしました。次回の配置でリンクも移ります。";
    exe_not_there(exe: &str): "{exe} is not in that folder", "该文件夹中没有 {exe}", "該資料夾中沒有 {exe}", "そのフォルダーに {exe} がありません";
    not_a_glb(path: &dyn Display): "{path}: not a .glb", "{path}：不是 .glb 文件", "{path}：不是 .glb 檔案", "{path}：.glb ではありません";
    already_in_pilots(name: &str): "{name} is already in the pilots folder", "{name} 已在驾驶员文件夹中", "{name} 已在駕駛員資料夾中", "{name} はすでにパイロットフォルダーにあります";
    many_models(name: &str): "{name} has more than one model in the pilots folder; keep one", "{name} 在驾驶员文件夹中有多个模型，请只保留一个", "{name} 在駕駛員資料夾中有多個模型，請只保留一個", "{name} のモデルがパイロットフォルダーに複数あります。1つだけ残してください";
    in_the_way(old: &dyn Display, new: &dyn Display): "{old} is in the way of {new}; remove one", "{old} 与 {new} 冲突，请删除其中一个", "{old} 與 {new} 衝突，請刪除其中一個", "{old} と {new} が重複しています。どちらかを削除してください";
    no_model_for(name: &str): "{name}: no model in the pilots folder", "{name}：驾驶员文件夹中没有模型", "{name}：駕駛員資料夾中沒有模型", "{name}：パイロットフォルダーにモデルがありません";
    foreign_link(name: &str): "{name} is a link this manager did not make, so it was left alone", "{name} 是并非本管理器创建的链接，因此未做改动", "{name} 是並非本管理器建立的連結，因此未做變更", "{name} はこのマネージャーが作ったリンクではないため、そのままにしました";
    in_both(name: &str): "{name} is in both the game and the pilots folder; rename or remove one", "{name} 同时存在于游戏和驾驶员文件夹中，请重命名或删除其中一个", "{name} 同時存在於遊戲和駕駛員資料夾中，請重新命名或刪除其中一個", "{name} がゲームとパイロットフォルダーの両方にあります。どちらかの名前を変えるか削除してください";
    same_id(extra: &dyn Display, kept: &dyn Display): "{extra}: same mod id as {kept}, which is used instead", "{extra}：与 {kept} 的模组 id 相同，改用后者", "{extra}：與 {kept} 的模組 id 相同，改用後者", "{extra}：{kept} と同じMOD idのため、そちらを使います";
    bad_mod_id(id: &str): "id \"{id}\" must use only lower case letters, digits, - and _", "id“{id}”只能使用小写字母、数字、- 和 _", "id「{id}」只能使用小寫字母、數字、- 和 _", "id「{id}」に使えるのは英小文字、数字、- と _ だけです";
    active_profile_missing(name: &str): "the active profile \"{name}\" is not in the file", "当前配置档“{name}”不在文件中", "目前的設定檔「{name}」不在檔案中", "使用中のプロファイル「{name}」がファイルにありません";
    sound_too_big(mb: f64, max: u64): "it is {mb:.1} MB, and the game takes up to {max} MB", "文件大小为 {mb:.1} MB，游戏最多支持 {max} MB", "檔案大小為 {mb:.1} MB，遊戲最多支援 {max} MB", "{mb:.1} MB あります。ゲームが扱えるのは {max} MB までです";
    wrong_contents(extension: &str): "its contents are not {extension} audio", "文件内容不是 {extension} 音频", "檔案內容不是 {extension} 音訊", "中身が {extension} 音声ではありません";
    cant_play(why: &str): "it can't be played: {why}", "无法播放：{why}", "無法播放：{why}", "再生できません：{why}";
    damaged_with(why: &dyn Display): "it is damaged ({why})", "文件已损坏（{why}）", "檔案已損毀（{why}）", "壊れています（{why}）";

    // Errors. Their values arrive as text.
    err_json(path: String, why: String): "{path}: invalid JSON: {why}", "{path}：JSON 无效：{why}", "{path}：JSON 無效：{why}", "{path}：JSONが不正です：{why}";
    err_zip(path: String, why: String): "{path}: not a readable zip: {why}", "{path}：无法读取的 zip：{why}", "{path}：無法讀取的 zip：{why}", "{path}：読み込めないzipです：{why}";
    err_not_a_mod(path: String, why: String): "{path}: not a mod ({why})", "{path}：不是模组（{why}）", "{path}：不是模組（{why}）", "{path}：MODではありません（{why}）";
    err_manifest(why: String): "invalid mod.json: {why}", "mod.json 无效：{why}", "mod.json 無效：{why}", "mod.json が不正です：{why}";
    err_future_version(file: String, found: String, supported: String): "{file} was written by a newer version of this tool (file version {found}, this tool understands up to {supported})", "{file} 由更新版本的本工具写入（文件版本 {found}，本工具最高支持 {supported}）", "{file} 由較新版本的本工具寫入（檔案版本 {found}，本工具最高支援 {supported}）", "{file} は新しいバージョンのこのツールで作成されています（ファイル版 {found}、対応は {supported} まで）";
    err_bad_version(file: String): "{file}: missing or invalid \"version\" field", "{file}：缺少或无效的 \"version\" 字段", "{file}：缺少或無效的 \"version\" 欄位", "{file}：\"version\" フィールドがないか不正です";
    err_already_stored(id: String): "a mod with id \"{id}\" is already in the store", "模组库中已有 id 为“{id}”的模组", "模組庫中已有 id 為「{id}」的模組", "id「{id}」のMODはすでにあります";
    err_not_ours(path: String): "{path} is not ours (it does not match the store), so it was left alone", "{path} 不是本管理器的内容（与模组库不符），因此未做改动", "{path} 不是本管理器的內容（與模組庫不符），因此未做變更", "{path} は管理対象外（保管内容と一致しない）のため、そのままにしました";
    err_link(kind: String, why: String): "link {kind} is not valid for this mod: {why}", "此模组无法使用 {kind} 链接：{why}", "此模組無法使用 {kind} 連結：{why}", "このMODには {kind} リンクを使えません：{why}";
    err_watch(path: String, why: String): "{path}: cannot watch for changes: {why}", "{path}：无法监视变更：{why}", "{path}：無法監看變更：{why}", "{path}：変更を監視できません：{why}";
    err_changed_on_disk(path: String, file: String): "{path}: {file} changed since it was opened, so it was not saved", "{path}：{file} 在打开后已被更改，因此未保存", "{path}：{file} 在開啟後已被變更，因此未儲存", "{path}：{file} は開いた後に変更されたため、保存していません";

    // Contact sheets.
    sheet_primitives(n: usize): "triangle primitives: {n}", "三角形图元：{n}", "三角形圖元：{n}", "三角形プリミティブ：{n}";
    sheet_images(n: usize): "base-colour images: {n}", "基础颜色贴图：{n}", "基礎顏色貼圖：{n}", "ベースカラー画像：{n}";
    sheet_views_subtitle(n: usize): "{n} views around the model (360°)", "{n} 个环绕模型的视角（360°）", "{n} 個環繞模型的視角（360°）", "モデルを一周する {n} 視点（360°）";
    sheet_status_rendering(done: usize, total: usize): "Rendering view {done}/{total}", "正在渲染视图 {done}/{total}", "正在渲染檢視 {done}/{total}", "ビューを描画中 {done}/{total}";
    sheet_exported(path: &dyn Display): "Contact sheet saved to {path}.", "联系表已保存到 {path}。", "聯絡表已儲存到 {path}。", "コンタクトシートを {path} に保存しました。";
    sheet_export_failed(why: &dyn Display): "The contact sheet could not be saved: {why}", "无法保存联系表：{why}", "無法儲存聯絡表：{why}", "コンタクトシートを保存できません：{why}";
    sheet_export_name(pilot: &str): "{pilot} contact sheet.jpg", "{pilot} 联系表.jpg", "{pilot} 聯絡表.jpg", "{pilot} コンタクトシート.jpg";
    sheet_preview_failed(why: String): "The finished sheet could not be shown: {why}", "无法显示已完成的联系表：{why}", "無法顯示已完成的聯絡表：{why}", "完成したシートを表示できません：{why}";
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
    fn a_locale_picks_its_language() {
        for (tag, lang) in [
            ("en-US", Lang::En),
            ("fr-FR", Lang::En),
            ("ja-JP", Lang::Ja),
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
