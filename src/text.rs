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
}

impl Lang {
    /// The language of a locale tag such as `zh-TW` or `ja-JP`.
    pub fn from_locale(tag: &str) -> Self {
        let tag = tag.to_ascii_lowercase().replace('_', "-");
        let has = |part: &str| tag.split('-').any(|p| p == part);
        match tag.split('-').next() {
            Some("ja") => Self::Ja,
            Some("ko") => Self::Ko,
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
        4 => Lang::Ko,
        _ => Lang::En,
    }
}

/// Fixed text.
macro_rules! fixed {
    ($($name:ident: $en:literal, $hans:literal, $hant:literal, $ja:literal, $ko:literal;)*) => {
        $(pub fn $name() -> &'static str {
            match lang() {
                Lang::En => $en,
                Lang::ZhHans => $hans,
                Lang::ZhHant => $hant,
                Lang::Ja => $ja,
                Lang::Ko => $ko,
            }
        })*
        #[cfg(test)]
        const FIXED: &[[&str; 5]] = &[$([$en, $hans, $hant, $ja, $ko]),*];
    };
}

/// Text with values in it. `{s}` is an English plural ending, which the others leave out.
macro_rules! filled {
    ($($name:ident($($arg:ident: $ty:ty),+): $en:literal, $hans:literal, $hant:literal, $ja:literal, $ko:literal;)*) => {
        $(pub fn $name($($arg: $ty),+) -> String {
            match lang() {
                Lang::En => format!($en),
                Lang::ZhHans => format!($hans),
                Lang::ZhHant => format!($hant),
                Lang::Ja => format!($ja),
                Lang::Ko => format!($ko),
            }
        })*
        #[cfg(test)]
        const FILLED: &[[&str; 5]] = &[$([$en, $hans, $hant, $ja, $ko]),*];
    };
}

fixed! {
    // The Multiplayer page.
    tab_multiplayer: "Multiplayer", "联机", "連線遊玩", "マルチプレイ", "멀티플레이";
    mp_nothing: "Your enabled mods are all your own. You can join an unmodded host.", "已启用的模组都只影响你自己。可以加入未装模组的主机。", "已啟用的模組都只影響你自己。可以加入未裝模組的主機。", "有効なMODはすべて自分だけのものです。MODなしのホストに参加できます。", "켜진 모드는 모두 나에게만 적용됩니다. 모드가 없는 호스트에 참가할 수 있습니다.";
    mp_rule: "Everyone in a game needs the same data. Textures, clothing, research trees and replaced sounds are your own.", "同一局的所有人需要相同的数据。贴图、服装、研究树和替换的声音只影响自己。", "同一局的所有人需要相同的資料。貼圖、服裝、研究樹和替換的聲音只影響自己。", "同じゲームの全員に同じデータが必要です。テクスチャ、服装、研究ツリー、差し替えた音は自分だけのものです。", "같은 게임의 모두에게 같은 데이터가 필요합니다. 텍스처, 의상, 연구 트리, 교체한 소리는 나에게만 적용됩니다.";
    mp_compare_hint: "Ask the host to copy the list again after changing mods.", "主机更换模组后请让对方重新复制列表。", "主機更換模組後請讓對方重新複製清單。", "ホストがMODを変えたら、もう一度コピーしてもらってください。", "호스트가 모드를 바꾸면 목록을 다시 복사해 달라고 하세요.";
    mp_copy: "Copy my list", "复制我的列表", "複製我的清單", "自分のリストをコピー", "내 목록 복사";
    mp_copied: "Copied your multiplayer list.", "已复制联机列表。", "已複製連線清單。", "マルチプレイ用リストをコピーしました。", "멀티플레이 목록을 복사했습니다.";
    mp_compare: "Compare with a pasted list", "与粘贴的列表比较", "與貼上的清單比較", "貼り付けたリストと比較", "붙여넣은 목록과 비교";
    mp_stop: "Stop comparing", "停止比较", "停止比較", "比較をやめる", "비교 끝내기";
    mp_paste_here: "Paste the other player's list here", "在此粘贴对方的列表", "在此貼上對方的清單", "相手のリストをここに貼り付け", "상대의 목록을 여기에 붙여넣으세요";
    mp_not_a_list: "That is not a whole mod list. Ask the other player to use Copy my list.", "这不是完整的模组列表。请让对方使用“复制我的列表”。", "這不是完整的模組清單。請讓對方使用「複製我的清單」。", "完全なMODリストではありません。相手に「自分のリストをコピー」を使ってもらってください。", "온전한 모드 목록이 아닙니다. 상대에게 \"내 목록 복사\"를 사용해 달라고 하세요.";
    mp_running: "The game is running. Restart it to apply your changes.", "游戏正在运行。重启游戏后更改才会生效。", "遊戲執行中。重新啟動遊戲後變更才會生效。", "ゲームが実行中です。変更を反映するには再起動してください。", "게임이 실행 중입니다. 변경을 적용하려면 다시 시작하세요.";
    mp_tick_hint: "A mod you have never used also needs ticking in the game's MODS menu, then a game restart.", "从未用过的模组还需要在游戏的 MODS 菜单中勾选，然后重启游戏。", "從未用過的模組還需要在遊戲的 MODS 選單中勾選，然後重新啟動遊戲。", "初めて使うMODは、ゲームのMODSメニューでもチェックを入れてから再起動してください。", "처음 쓰는 모드는 게임의 MODS 메뉴에서도 체크한 뒤 게임을 다시 시작해야 합니다.";
    mp_actions: "Recommended Actions", "建议操作", "建議操作", "推奨される対応", "권장 조치";
    mp_copy_actions: "Copy actions", "复制操作", "複製操作", "対応をコピー", "조치 복사";
    mp_actions_copied: "Copied the recommended actions.", "已复制建议操作。", "已複製建議操作。", "推奨される対応をコピーしました。", "권장 조치를 복사했습니다.";
    mp_no_guarantee: "Following these actions does not guarantee that you can connect. The game has the final say.", "按照这些操作处理并不保证能够联机，最终由游戏决定。", "依照這些操作處理並不保證能夠連線，最終由遊戲決定。", "この対応を行っても接続できるとは限りません。最終的にはゲームが判断します。", "이 조치를 따라도 접속이 보장되지는 않습니다. 최종 판단은 게임이 합니다.";
    mp_name: "Name", "名称", "名稱", "名前", "이름";
    mp_version: "Version", "版本", "版本", "バージョン", "버전";
    mp_code: "Code", "校验码", "校驗碼", "コード", "코드";
    mp_files: "Files that count", "需要一致的文件", "需要一致的檔案", "一致が必要なファイル", "일치해야 하는 파일";
    mp_yours: "Yours", "你的", "你的", "自分", "내 것";
    mp_theirs: "Theirs", "对方的", "對方的", "相手", "상대 것";
    mp_difference: "Difference", "差异", "差異", "違い", "차이";
    mp_to_do: "What to do", "处理方法", "處理方法", "対処", "할 일";
    mp_same: "SAME", "相同", "相同", "同じ", "같음";
    mp_mismatch: "DOESN'T MATCH", "不一致", "不一致", "不一致", "불일치";
    mp_get_file: "get it from them, drop it here", "向对方获取并拖到这里", "向對方取得並拖到這裡", "相手から入手してここにドロップ", "상대에게 받아 여기에 끌어 놓기";
    mp_get_their_copy: "get their copy", "获取对方的文件", "取得對方的檔案", "相手のファイルを入手", "상대의 파일 받기";
    mp_tick_it: "tick it on the Mods tab", "在模组页勾选", "在模組分頁勾選", "MODタブでチェックを入れる", "모드 탭에서 체크";
    mp_send_or_untick: "send it to them, or untick it", "发给对方，或取消勾选", "傳給對方，或取消勾選", "相手に送るか、チェックを外す", "상대에게 보내거나 체크 해제";
    mp_see_warnings: "see the warnings above", "见上方警告", "見上方警告", "上の警告を参照", "위의 경고 확인";
    mp_not_installed: "not installed", "未安装", "未安裝", "未導入", "설치 안 됨";
    mp_not_listed: "not listed", "不在列表中", "不在清單中", "リストにない", "목록에 없음";
    // The override.cfg scripts in the side pane.
    script_mods: "SCRIPT MODS", "脚本模组", "指令碼模組", "スクリプトMOD", "스크립트 모드";
    badge_runs_code: "RUNS CODE", "运行代码", "執行程式碼", "コード実行", "코드 실행";
    badge_off: "OFF", "已关闭", "已關閉", "オフ", "꺼짐";
    badge_changed: "CHANGED", "已更改", "已變更", "変更あり", "변경됨";
    hint_scripts_on: "These scripts run with full access to your Windows account. The manager doesn't check them.", "这些脚本以你的 Windows 账户的完整权限运行。管理器不会检查它们。", "這些指令碼以你的 Windows 帳戶完整權限執行。管理員不會檢查它們。", "これらのスクリプトは、あなたの Windows アカウントのすべての権限で実行されます。マネージャーは内容を確認しません。", "이 스크립트는 Windows 계정의 모든 권한으로 실행됩니다. 관리자는 내용을 검사하지 않습니다.";
    hint_scripts_off: "These scripts won't load. Their files are still in the game folder.", "这些脚本不会加载。它们的文件仍在游戏文件夹中。", "這些指令碼不會載入。它們的檔案仍在遊戲資料夾中。", "これらのスクリプトは読み込まれません。ファイルはゲームフォルダーに残っています。", "이 스크립트는 로드되지 않습니다. 파일은 게임 폴더에 그대로 있습니다.";
    script_dialog_access: "It can read, change and delete your files, and use the network. The manager and the game don't check what it does.", "它可以读取、修改和删除你的文件，并使用网络。管理器和游戏都不会检查它做什么。", "它可以讀取、修改和刪除你的檔案，並使用網路。管理員和遊戲都不會檢查它做什麼。", "ファイルの読み取り、変更、削除と、ネットワークの利用ができます。マネージャーもゲームも、その動作を確認しません。", "파일을 읽고, 바꾸고, 삭제할 수 있으며 네트워크를 사용할 수 있습니다. 관리자도 게임도 무엇을 하는지 검사하지 않습니다.";
    script_dialog_trust: "Only turn it on if you trust where you got it.", "只有在信任其来源时才开启。", "只有在信任其來源時才開啟。", "入手元を信頼できる場合にのみオンにしてください。", "받은 곳을 신뢰할 때만 켜세요.";
    turn_on: "Turn on", "开启", "開啟", "オンにする", "켜기";
    script_unfollowable: "The manager can't follow this file, so it can't switch this script, and one shown as running may not be. A box works when each line of override.cfg is a [section], a ; comment or a plain Name=\"res://path\" setting, the file has no BOM, and every line for the name loads a script from outside mods.", "管理器无法解析此文件的写法，因此无法切换此脚本，显示为运行的脚本也可能并未运行。仅当 override.cfg 的每一行都是 [分区]、; 注释或简单的 Name=\"res://path\" 设置、文件没有 BOM，且该名称的每一行都加载 mods 之外的脚本时，开关才可用。", "管理器無法解析此檔案的寫法，因此無法切換此指令碼，顯示為執行的指令碼也可能並未執行。僅當 override.cfg 的每一行都是 [區段]、; 註解或簡單的 Name=\"res://path\" 設定、檔案沒有 BOM，且該名稱的每一行都載入 mods 以外的指令碼時，開關才可用。", "このファイルの書き方を解釈できないため、このスクリプトは切り替えられません。実行と表示されていても実行されない場合があります。override.cfg の各行が [セクション]、; コメント、または単純な Name=\"res://path\" 形式の設定で、ファイルに BOM がなく、その名前のすべての行が mods の外のスクリプトを読み込むときにチェックボックスが使えます。", "이 파일의 작성 방식을 해석할 수 없어 이 스크립트를 켜고 끌 수 없으며, 실행으로 표시된 것이 실행되지 않을 수도 있습니다. override.cfg의 모든 줄이 [섹션], ; 주석 또는 단순한 Name=\"res://path\" 설정이고, 파일에 BOM이 없으며, 해당 이름의 모든 줄이 mods 밖의 스크립트를 불러올 때만 상자를 쓸 수 있습니다.";
    running_no_script_change: "The game is running. Close it to change which scripts load.", "游戏正在运行。请关闭游戏后再更改要加载的脚本。", "遊戲執行中。請關閉遊戲後再變更要載入的指令碼。", "ゲームが実行中です。読み込むスクリプトを変更するにはゲームを閉じてください。", "게임이 실행 중입니다. 로드할 스크립트를 바꾸려면 게임을 닫으세요.";
    override_changed: "override.cfg changed on disk, so nothing was written. The list has been read again.", "override.cfg 在磁盘上已更改，因此未写入任何内容。列表已重新读取。", "override.cfg 在磁碟上已變更，因此未寫入任何內容。清單已重新讀取。", "override.cfg がディスク上で変更されたため、何も書き込んでいません。一覧を読み直しました。", "디스크의 override.cfg가 바뀌어 아무것도 쓰지 않았습니다. 목록을 다시 읽었습니다.";
    override_read_only: "override.cfg is read-only, so nothing was written.", "override.cfg 是只读的，因此未写入任何内容。", "override.cfg 為唯讀，因此未寫入任何內容。", "override.cfg は読み取り専用のため、何も書き込んでいません。", "override.cfg가 읽기 전용이라 아무것도 쓰지 않았습니다.";
    // The research tree page.
    badge_research: "RESEARCH", "研发", "研發", "研究", "연구";
    add_research: "Research tree", "研发树", "研發樹", "研究ツリー", "연구 트리";
    points_card: "POINTS", "点数", "點數", "ポイント", "포인트";
    earn_card: "EARNED FROM SORTIES", "出击所得", "出擊所得", "出撃で獲得", "출격 보상";
    nodes_card: "RESEARCH NODES", "研发节点", "研發節點", "研究ノード", "연구 노드";
    points_own: "These points are this mod's own. The game has none.", "这些点数属于本模组。游戏本身没有任何点数。", "這些點數屬於本模組。遊戲本身沒有任何點數。", "これらのポイントはこのMOD独自のものです。ゲーム本体にはありません。", "이 포인트는 이 모드의 것입니다. 게임 자체에는 포인트가 없습니다.";
    points_name: "Points", "点数", "點數", "ポイント", "포인트";
    short_name: "Short name", "简称", "簡稱", "略称", "줄임 이름";
    short_name_help: "The game shows this on costs. Up to 4 letters.", "游戏在费用上显示此名称。最多 4 个字母。", "遊戲在費用上顯示此名稱。最多 4 個字母。", "ゲームはコストにこの名前を表示します。4文字までです。", "게임이 비용에 표시하는 이름입니다. 최대 4자입니다.";
    points_start: "Start", "初始值", "初始值", "初期値", "시작값";
    points_start_help: "What a player has before their first sortie with the mod.", "玩家首次带此模组出击前持有的数量。", "玩家首次帶此模組出擊前持有的數量。", "このMODで最初に出撃する前の所持量です。", "이 모드로 처음 출격하기 전에 가진 양입니다.";
    points_cap: "Most held", "持有上限", "持有上限", "所持上限", "최대 보유";
    add_points: "Add points", "添加点数", "新增點數", "ポイントを追加", "포인트 추가";
    earn_none: "Add points first.", "请先添加点数。", "請先新增點數。", "先にポイントを追加してください。", "먼저 포인트를 추가하세요.";
    earn_sortie: "Each sortie", "每次出击", "每次出擊", "出撃ごと", "출격마다";
    earn_victory: "Victory", "胜利", "勝利", "勝利", "승리";
    earn_pyrrhic: "Pyrrhic victory", "惨胜", "慘勝", "辛勝", "상처뿐인 승리";
    earn_outcome_help: "Extra points by how the sortie ended. A Pyrrhic victory is a costly win.", "按出击结果追加的点数。惨胜指代价惨重的胜利。", "依出擊結果追加的點數。慘勝指代價慘重的勝利。", "出撃の結果に応じた追加ポイントです。辛勝は損害の大きい勝利です。", "출격 결과에 따른 추가 포인트입니다. 상처뿐인 승리는 피해가 큰 승리입니다.";
    earn_grade_help: "Extra points by the sortie's final grade.", "按出击最终评级追加的点数。", "依出擊最終評級追加的點數。", "出撃の最終評価に応じた追加ポイントです。", "출격 최종 등급에 따른 추가 포인트입니다.";
    earn_kill: "Each BETA kill", "每击杀一只 BETA", "每擊殺一隻 BETA", "BETA撃破ごと", "BETA 처치마다";
    earn_max: "Most per sortie", "单次出击上限", "單次出擊上限", "1出撃の上限", "출격당 최대";
    earn_max_help: "0 means no limit.", "0 表示无上限。", "0 表示無上限。", "0は上限なしです。", "0은 제한 없음입니다.";
    earn_more: "Kills by class, missions", "按种类击杀、任务", "按種類擊殺、任務", "種類別撃破、任務", "종류별 처치, 임무";
    earn_withdrawn: "Withdrawn", "撤退", "撤退", "撤退", "철수";
    earn_total_loss: "Total loss", "全军覆没", "全軍覆沒", "全滅", "전멸";
    class_fort: "Fort-class", "要塞级", "要塞級", "要塞級", "요새급";
    class_heavy_laser: "Heavy laser-class", "重光线级", "重光線級", "重光線級", "중광선급";
    blade_kills: "Blade kills", "近战击杀", "近戰擊殺", "ブレード撃破", "도검 처치";
    node_name: "Name", "名称", "名稱", "名前", "이름";
    node_desc: "Description", "说明", "說明", "説明", "설명";
    node_cost: "Cost", "费用", "費用", "コスト", "비용";
    node_needs: "Needs", "前置", "前置", "前提", "선행";
    node_unlocks: "Unlocks", "解锁", "解鎖", "解禁", "해금";
    add_node: "Add node", "添加节点", "新增節點", "ノードを追加", "노드 추가";
    add_cost: "Add cost", "添加费用", "新增費用", "コストを追加", "비용 추가";
    add_to_needs: "Add to Needs", "添加到依赖", "加入相依", "依存に追加", "필요 목록에 추가";
    research_multiplayer: "Players don't need the same research trees. Items a tree locks are separate files, which they do need.", "玩家不需要相同的研发树。研发树锁定的装备是单独的文件，这些文件需要一致。", "玩家不需要相同的研發樹。研發樹鎖定的裝備是單獨的檔案，這些檔案需要一致。", "研究ツリーは全員同じでなくてもかまいません。ツリーが解禁する装備は別のファイルで、そちらは全員に必要です。", "연구 트리는 서로 같지 않아도 됩니다. 트리가 잠그는 장비는 별도 파일이며, 그 파일은 모두에게 필요합니다.";
    // A custom TSF's page.
    nozzle_card: "NOZZLE", "喷口", "噴口", "ノズル", "노즐";
    cockpit_card: "COCKPIT", "座舱", "座艙", "コックピット", "조종석";
    nozzle_unit: "Unit", "单元", "單元", "ユニット", "유닛";
    unit_right: "Right", "右", "右", "右", "오른쪽";
    unit_left: "Left", "左", "左", "左", "왼쪽";
    mirror_to_left: "Mirror to the left", "镜像到左侧", "鏡像到左側", "左にミラー", "왼쪽에 대칭 적용";
    mirror_to_right: "Mirror to the right", "镜像到右侧", "鏡像到右側", "右にミラー", "오른쪽에 대칭 적용";
    nozzle_mirror_help: "One set of numbers for both jump units.", "两个跳跃单元共用一组数值。", "兩個跳躍單元共用一組數值。", "左右のジャンプユニットで同じ数値を使います。", "양쪽 점프 유닛이 같은 값을 씁니다.";
    nozzle_x: "Out", "向外", "向外", "外側", "바깥";
    nozzle_x_help: "Moves the flame away from the machine's middle.", "将尾焰移离机体中线。", "將尾焰移離機體中線。", "噴射炎を機体の中心から外側へ動かします。", "분사염을 기체 중심에서 바깥으로 옮깁니다.";
    nozzle_y: "Up", "向上", "向上", "上", "위";
    nozzle_y_help: "Moves the flame up.", "将尾焰上移。", "將尾焰上移。", "噴射炎を上へ動かします。", "분사염을 위로 옮깁니다.";
    nozzle_z: "Back", "向后", "向後", "後ろ", "뒤";
    nozzle_z_help: "Moves the flame toward the machine's back.", "将尾焰向机体后方移动。", "將尾焰向機體後方移動。", "噴射炎を機体の後ろへ動かします。", "분사염을 기체 뒤쪽으로 옮깁니다.";
    nozzle_pitch: "Pitch", "俯仰", "俯仰", "ピッチ", "피치";
    nozzle_pitch_help: "Tips the flame up, or down with a negative number.", "使尾焰上抬，负数则下压。", "使尾焰上抬，負數則下壓。", "噴射炎を上に傾けます。負の値で下に傾きます。", "분사염을 위로 기울입니다. 음수는 아래로 기울입니다.";
    nozzle_yaw: "Outward", "外偏", "外偏", "外向き", "바깥 방향";
    nozzle_yaw_help: "Tips the flame outward, or inward with a negative number.", "使尾焰向外偏，负数则向内。", "使尾焰向外偏，負數則向內。", "噴射炎を外へ向けます。負の値で内へ向きます。", "분사염을 바깥으로 기울입니다. 음수는 안쪽입니다.";
    nozzle_size: "Size", "大小", "大小", "大きさ", "크기";
    nozzle_size_help: "The flame's width and length, as a multiple.", "尾焰宽度和长度的倍数。", "尾焰寬度和長度的倍數。", "噴射炎の幅と長さの倍率です。", "분사염의 너비와 길이 배율입니다.";
    nozzle_roll: "Roll", "翻滚", "翻滾", "ロール", "롤";
    nozzle_roll_help: "Spins the flame about its length, its outer edge up.", "绕尾焰长轴旋转，使外缘上抬。", "繞尾焰長軸旋轉，使外緣上抬。", "噴射炎を長さの軸で回し、外側の縁を上げます。", "분사염을 길이 축으로 돌려 바깥 가장자리를 올립니다.";
    nozzle_width: "Width", "宽度", "寬度", "幅", "너비";
    nozzle_width_help: "The flame across the unit, as a multiple of the base machine's.", "尾焰横向尺寸，为基础机体的倍数。", "尾焰橫向尺寸，為基礎機體的倍數。", "ユニットを横切る向きの噴射炎。ベース機体の倍率です。", "유닛 가로 방향의 분사염, 기반 기체 대비 배율입니다.";
    nozzle_thickness: "Thickness", "厚度", "厚度", "厚み", "두께";
    nozzle_thickness_help: "The flame through the unit, as a multiple of the base machine's.", "尾焰厚度方向尺寸，为基础机体的倍数。", "尾焰厚度方向尺寸，為基礎機體的倍數。", "ユニットの厚み方向の噴射炎。ベース機体の倍率です。", "유닛 두께 방향의 분사염, 기반 기체 대비 배율입니다.";
    nozzle_flame: "Flame", "尾焰", "尾焰", "噴射炎", "분사염";
    nozzle_no_model: "The model couldn't be loaded, so type the numbers.", "无法加载模型，请直接输入数值。", "無法載入模型，請直接輸入數值。", "モデルを読み込めないため、数値を入力してください。", "모델을 불러올 수 없으니 값을 직접 입력하세요.";
    nozzle_adjust_help: "Open the machine's model and drag the colored arrows to place the flame.", "打开机体模型，拖动彩色箭头放置尾焰。", "開啟機體模型，拖曳彩色箭頭放置尾焰。", "機体のモデルを開き、色付きの矢印をドラッグして噴射炎を置きます。", "기체 모델을 열고 색깔 있는 화살표를 끌어 분사염을 배치합니다.";
    nozzle_tool_controls: "  Drag a colored arrow to move the flame · drag elsewhere to rotate · right-drag to pan · scroll to zoom", "  拖动彩色箭头移动尾焰 · 拖动其他位置旋转 · 右键拖动平移 · 滚轮缩放", "  拖曳彩色箭頭移動尾焰 · 拖曳其他位置旋轉 · 右鍵拖曳平移 · 滾輪縮放", "  色付きの矢印をドラッグして噴射炎を移動 · 他をドラッグで回転 · 右ドラッグで移動 · スクロールで拡大縮小", "  색깔 있는 화살표를 끌어 분사염 이동 · 다른 곳을 끌어 회전 · 오른쪽 끌기로 이동 · 스크롤로 확대/축소";
    system_voice: "System voice", "系统语音", "系統語音", "システム音声", "시스템 음성";
    system_voice_help: "The language of the machine's system voice. A player who picks another cockpit voice in the settings hears that one.", "机体系统语音的语言。若玩家在设置中选择了其他座舱语音，则播放其选择的语音。", "機體系統語音的語言。若玩家在設定中選擇了其他座艙語音，則播放其選擇的語音。", "機体のシステム音声の言語です。設定で別のコックピット音声を選んだプレイヤーには、その音声が流れます。", "기체 시스템 음성의 언어입니다. 설정에서 다른 조종석 음성을 고른 플레이어에게는 그 음성이 들립니다.";
    voice_japanese: "Japanese", "日语", "日語", "日本語", "일본어";
    voice_american: "American English", "美式英语", "美式英語", "アメリカ英語", "미국 영어";
    voice_russian: "Russian", "俄语", "俄語", "ロシア語", "러시아어";
    voice_german: "German", "德语", "德語", "ドイツ語", "독일어";
    voice_chinese: "Chinese", "中文", "中文", "中国語", "중국어";
    cockpit_block: "Cockpit block", "座舱模块", "座艙模組", "コックピットブロック", "조종석 블록";
    cockpit_block_help: "The base machine's cockpit block, which is drawn over the model. The view from the cockpit does not change.", "基础机体的座舱模块，会叠加显示在模型上。座舱内视角不变。", "基礎機體的座艙模組，會疊加顯示在模型上。座艙內視角不變。", "ベース機体のコックピットブロックは、モデルに重ねて描かれます。コックピット視点は変わりません。", "기반 기체의 조종석 블록은 모델 위에 그려집니다. 조종석 시점은 바뀌지 않습니다.";
    cockpit_hide: "Hide it from outside", "从外部隐藏", "從外部隱藏", "外から隠す", "밖에서 숨기기";
    cockpit_move: "Move x, y, z", "移动 x, y, z", "移動 x, y, z", "移動 x, y, z", "이동 x, y, z";
    cockpit_move_help: "Moves the cockpit block, in metres: x out, y up, z back.", "移动座舱模块，单位为米：x 向外，y 向上，z 向后。", "移動座艙模組，單位為公尺：x 向外，y 向上，z 向後。", "コックピットブロックをメートル単位で動かします：x は外側、y は上、z は後ろ。", "조종석 블록을 미터 단위로 옮깁니다: x 바깥, y 위, z 뒤.";
    custom_tsf_footer: "Joints and the model are set in the game's TSF BUILDER. Saving rewrites tsf.json and keeps what this page doesn't show.", "关节和模型在游戏的 TSF BUILDER 中设置。保存会重写 tsf.json，并保留本页未显示的内容。", "關節和模型在遊戲的 TSF BUILDER 中設定。儲存會重寫 tsf.json，並保留本頁未顯示的內容。", "関節とモデルはゲームの TSF BUILDER で設定します。保存すると tsf.json を書き直し、このページにない内容は残します。", "관절과 모델은 게임의 TSF BUILDER에서 설정합니다. 저장하면 tsf.json을 다시 쓰며, 이 페이지에 없는 내용은 유지합니다.";

    // The switch above each list.
    show_all: "All", "全部", "全部", "すべて", "전체";
    show_enabled: "Enabled", "已启用", "已啟用", "有効", "활성화됨";
    show_disabled: "Disabled", "已停用", "已停用", "無効", "비활성화됨";
    // The top bar, the settings and the status bar.
    version_unknown: "version unknown", "版本未知", "版本未知", "バージョン不明", "버전 알 수 없음";
    unknown: "unknown", "未知", "未知", "不明", "알 수 없음";
    game_folder_not_found: "Game folder not found", "未找到游戏文件夹", "找不到遊戲資料夾", "ゲームフォルダーが見つかりません", "게임 폴더를 찾을 수 없음";
    choose: "Choose…", "选择…", "選擇…", "選択…", "선택…";
    tab_editor: "Mod Editor", "模组编辑器", "模組編輯器", "MODエディター", "모드 편집기";
    enable_mod_editor_q: "Enable Mod Editor?", "启用模组编辑器？", "啟用模組編輯器？", "MODエディターを有効にしますか？", "모드 편집기를 활성화할까요?";
    enable_mod_editor_warning: "Game balance is your responsibility. Do not expect support from a mod's original author for a mod you have edited.", "游戏平衡由您自行负责。请不要指望模组原作者为您编辑过的模组提供支持。", "遊戲平衡由您自行負責。請不要期待模組原作者為您編輯過的模組提供支援。", "ゲームバランスは自己責任です。編集したMODについて、元の作者のサポートは期待しないでください。", "게임 밸런스는 사용자 책임입니다. 편집한 모드에 대해 원작자의 지원을 기대하지 마세요.";
    settings_hover: "Settings: game folder, mods and pilots folders, theme, language", "设置：游戏文件夹、模组和驾驶员文件夹、主题、语言", "設定：遊戲資料夾、模組與駕駛員資料夾、主題、語言", "設定：ゲームフォルダー、MODとパイロットのフォルダー、テーマ、言語", "설정: 게임 폴더, 모드 및 파일럿 폴더, 테마, 언어";
    refresh: "Refresh", "刷新", "重新整理", "更新", "새로고침";
    refresh_hover: "Read the game, mods and custom pilots folders again", "重新读取游戏、模组和自定义驾驶员文件夹", "重新讀取遊戲、模組與自訂駕駛員資料夾", "ゲーム、MOD、カスタムパイロットのフォルダーを読み直します", "게임, 모드, 사용자 지정 파일럿 폴더를 다시 읽습니다";
    launch: "Launch", "启动游戏", "啟動遊戲", "ゲーム起動", "게임 실행";
    launch_hover: "Deploy the ticked mods, then start the game", "部署勾选的模组，然后启动游戏", "部署勾選的模組，然後啟動遊戲", "チェックしたMODを配置してからゲームを起動します", "체크한 모드를 배포한 다음 게임을 시작합니다";
    unsaved_launch_q: "Launch the game with unsaved changes?", "有未保存的修改，仍要启动游戏吗？", "有未儲存的修改，仍要啟動遊戲嗎？", "未保存の変更があります。ゲームを起動しますか？", "저장하지 않은 변경 사항이 있습니다. 그래도 게임을 실행할까요?";
    unsaved_launch_warning: "Unsaved changes in the Mod Editor or a pilot's settings are not included in this run. Save or discard them first to use them.", "未保存的模组编辑或驾驶员设置修改不会包含在本次游戏中。如果要让它们生效，请先保存或放弃修改。", "未儲存的模組編輯或駕駛員設定修改不會包含在本次遊戲中。如果要讓它們生效，請先儲存或捨棄修改。", "MODエディターやパイロット設定の未保存の変更は、今回の起動には反映されません。反映するには、先に保存するか変更を破棄してください。", "모드 편집기 또는 파일럿 설정의 저장하지 않은 변경 사항은 이번 실행에 포함되지 않습니다. 적용하려면 먼저 저장하거나 변경 사항을 버리세요.";
    launch_anyway: "Launch anyway", "仍然启动", "仍然啟動", "このまま起動", "그대로 실행";
    dismiss: "Dismiss", "关闭", "關閉", "閉じる", "닫기";
    settings: "Settings", "设置", "設定", "設定", "설정";
    close: "Close", "关闭", "關閉", "閉じる", "닫기";
    game_folder: "GAME FOLDER", "游戏文件夹", "遊戲資料夾", "ゲームフォルダー", "게임 폴더";
    not_found_yet: "Not found yet", "尚未找到", "尚未找到", "まだ見つかりません", "아직 찾지 못함";
    change: "Change…", "更改…", "變更…", "変更…", "변경…";
    game_folder_hover: "Choose the folder that contains NDIV.exe", "选择包含 NDIV.exe 的文件夹", "選擇包含 NDIV.exe 的資料夾", "NDIV.exe があるフォルダーを選びます", "NDIV.exe가 있는 폴더를 선택합니다";
    mods_folder: "MODS FOLDER", "模组文件夹", "模組資料夾", "MODフォルダー", "모드 폴더";
    mods_folder_hover: "Choose the folder your mods are built into", "选择模组构建输出的文件夹", "選擇模組建置輸出的資料夾", "MODのビルド先フォルダーを選びます", "모드를 빌드해 출력하는 폴더를 선택합니다";
    use_default: "Use default", "使用默认", "使用預設", "既定に戻す", "기본값 사용";
    default_mods_hover: "Use the store folder beside the manager", "使用管理器旁边的 store 文件夹", "使用管理器旁邊的 store 資料夾", "マネージャーと同じ場所の store フォルダーを使います", "매니저 옆의 store 폴더를 사용합니다";
    pilots_folder: "CUSTOM PILOTS FOLDER", "自定义驾驶员文件夹", "自訂駕駛員資料夾", "カスタムパイロットのフォルダー", "사용자 지정 파일럿 폴더";
    pilots_folder_hover: "Choose the folder your .glb models are in", "选择存放 .glb 模型的文件夹", "選擇存放 .glb 模型的資料夾", ".glb モデルがあるフォルダーを選びます", ".glb 모델이 있는 폴더를 선택합니다";
    default_pilots_hover: "Use the custom_pilots folder beside the manager", "使用管理器旁边的 custom_pilots 文件夹", "使用管理器旁邊的 custom_pilots 資料夾", "マネージャーと同じ場所の custom_pilots フォルダーを使います", "매니저 옆의 custom_pilots 폴더를 사용합니다";
    theme: "THEME", "主题", "主題", "テーマ", "테마";
    theme_system: "System", "跟随系统", "跟隨系統", "システム", "시스템 설정";
    theme_light: "Light", "浅色", "淺色", "ライト", "라이트";
    theme_dark: "Dark", "深色", "深色", "ダーク", "다크";
    language: "LANGUAGE", "语言", "語言", "言語", "언어";
    language_system: "System", "跟随系统", "跟隨系統", "システム", "시스템 설정";
    done: "Done", "完成", "完成", "完了", "완료";
    delete_permanent: "This cannot be undone. The files are permanently deleted, not moved to the Recycle Bin.", "此操作无法撤销。文件会被永久删除，不会移到回收站。", "此操作無法復原。檔案會被永久刪除，不會移到資源回收筒。", "この操作は元に戻せません。ファイルはごみ箱に移されず、完全に削除されます。", "이 작업은 되돌릴 수 없습니다. 파일은 휴지통으로 이동하지 않고 영구적으로 삭제됩니다.";
    delete: "Delete", "删除", "刪除", "削除", "삭제";
    cancel: "Cancel", "取消", "取消", "キャンセル", "취소";
    watching: "watching for new builds", "正在监视新构建", "正在監看新建置", "新しいビルドを監視中", "새 빌드 감시 중";
    not_watching: "not watching", "未在监视", "未在監看", "監視していません", "감시하지 않음";
    game_running: "game running", "游戏运行中", "遊戲執行中", "ゲーム実行中", "게임 실행 중";

    // The mod list and the pane beside it.
    all_fields: "All fields", "所有字段", "所有欄位", "すべての項目", "모든 필드";
    field_name: "Name", "名称", "名稱", "名前", "이름";
    field_version: "Version", "版本", "版本", "バージョン", "버전";
    field_game_version: "Game version", "游戏版本", "遊戲版本", "ゲームバージョン", "게임 버전";
    field_author: "Author", "作者", "作者", "作者", "제작자";
    hint_all: "Filter mods: name, version, game version, author…", "筛选模组：名称、版本、游戏版本、作者…", "篩選模組：名稱、版本、遊戲版本、作者…", "MODを絞り込み：名前、バージョン、ゲームバージョン、作者…", "모드 필터: 이름, 버전, 게임 버전, 제작자…";
    hint_name: "Filter by name…", "按名称筛选…", "依名稱篩選…", "名前で絞り込み…", "이름으로 필터…";
    hint_version: "Filter by mod version…", "按模组版本筛选…", "依模組版本篩選…", "MODのバージョンで絞り込み…", "모드 버전으로 필터…";
    hint_game_version: "Filter by game version, such as 0.7…", "按游戏版本筛选，例如 0.7…", "依遊戲版本篩選，例如 0.7…", "ゲームバージョンで絞り込み（例：0.7）…", "게임 버전으로 필터(예: 0.7)…";
    hint_author: "Filter by author…", "按作者筛选…", "依作者篩選…", "作者で絞り込み…", "제작자로 필터…";
    edit: "Edit", "编辑", "編輯", "編集", "편집";
    edit_hover: "Open in Mod Editor", "在模组编辑器中打开", "在模組編輯器中開啟", "MODエディターで開きます", "모드 편집기에서 열기";
    edit_disabled_hover: "This mod has no gun or shield to edit", "此模组没有可编辑的枪械或盾牌", "此模組沒有可編輯的槍械或盾牌", "このMODには編集できる銃やシールドがありません", "이 모드에는 편집할 총기나 방패가 없습니다";
    open_location: "Open file location", "打开文件所在位置", "開啟檔案位置", "ファイルの場所を開く", "파일 위치 열기";
    select_all: "Select All", "全选", "全選", "すべて選択", "모두 선택";
    deselect_all: "Deselect All", "取消全选", "取消全選", "選択をすべて解除", "모두 선택 해제";
    disable: "Disable", "停用", "停用", "無効にする", "비활성화";
    enable: "Enable", "启用", "啟用", "有効にする", "활성화";
    installed: "INSTALLED", "已安装", "已安裝", "インストール済み", "설치됨";
    filter_field_hover: "What the filter box searches", "筛选框搜索的内容", "篩選框搜尋的內容", "絞り込み欄の検索対象", "필터 상자에서 검색할 항목";
    col_name: "NAME", "名称", "名稱", "名前", "이름";
    col_version: "VERSION", "版本", "版本", "版", "버전";
    col_game: "GAME", "游戏版本", "遊戲版本", "対応版", "게임";
    col_author: "AUTHOR", "作者", "作者", "作者", "제작자";
    col_added: "ADDED", "添加日期", "新增日期", "追加日", "추가일";
    col_format: "FORMAT", "格式", "格式", "形式", "형식";
    not_in_mods_folder: "NOT IN MODS FOLDER", "不在模组文件夹中", "不在模組資料夾中", "MODフォルダーにありません", "모드 폴더에 없음";
    badge_missing: "MISSING", "缺失", "缺少", "不足", "누락";
    missing_hover: "Ticked, but not in the mods folder right now. Click to untick it.", "已勾选，但目前不在模组文件夹中。点击可取消勾选。", "已勾選，但目前不在模組資料夾中。點一下可取消勾選。", "チェックされていますが、現在MODフォルダーにありません。クリックするとチェックを外します。", "체크되어 있지만 지금 모드 폴더에 없습니다. 클릭하면 체크가 해제됩니다.";
    mods_header: "MODS", "模组", "模組", "MOD", "모드";
    no_mods: "No mods yet.", "还没有模组。", "還沒有模組。", "MODはまだありません。", "아직 모드가 없습니다.";
    drop_mod: "Drop a .zip or mod folder onto this window to add one.", "将 .zip 或模组文件夹拖到此窗口即可添加。", "將 .zip 或模組資料夾拖到此視窗即可新增。", ".zip かMODフォルダーをこのウィンドウにドロップすると追加できます。", ".zip 또는 모드 폴더를 이 창에 끌어다 놓으면 추가됩니다.";
    badge_needs: "NEEDS A MOD", "缺少依赖", "缺少相依模組", "必要MODなし", "필요 모드 없음";
    badge_waiting: "WAITING", "等待中", "等待中", "待機中", "대기 중";
    badge_used: "USED", "生效", "生效", "使用", "사용됨";
    badge_overwritten: "OVERWRITTEN", "被覆盖", "被覆寫", "上書き", "덮어씀";
    badge_partly_overwritten: "PARTLY OVERWRITTEN", "部分被覆盖", "部分被覆寫", "一部上書き", "일부 덮어씀";
    conflicts_details: "Show details", "查看详情", "檢視詳細資訊", "詳細を表示", "자세히 보기";
    conflicts_order_known: "Mods are in load order. To make a mod win, move it lower in the game's MODS menu, then restart the game.", "模组按加载顺序排列。要让某个模组生效，请在游戏的 MODS 菜单中将其下移，然后重启游戏。", "模組依載入順序排列。要讓某個模組生效，請在遊戲的 MODS 選單中將其下移，然後重新啟動遊戲。", "MODは読み込み順に並んでいます。優先したいMODは、ゲームの MODS メニューで下に移動してからゲームを再起動してください。", "모드는 로드 순서대로 표시됩니다. 우선할 모드를 게임의 MODS 메뉴에서 아래로 옮긴 다음 게임을 다시 시작하세요.";
    conflicts_order_unknown: "Some of these mods are not in the game's MODS list yet, so which one wins is not known. It will be the lowest one.", "部分模组尚未出现在游戏的 MODS 列表中，因此还不知道哪个会生效。最靠下的模组会生效。", "部分模組尚未出現在遊戲的 MODS 清單中，因此還不知道哪個會生效。最下方的模組會生效。", "まだゲームの MODS 一覧にないMODがあるため、どれが優先されるかは不明です。一番下のMODが優先されます。", "아직 게임의 MODS 목록에 없는 모드가 있어 어느 모드가 우선할지 알 수 없습니다. 가장 아래에 있는 모드가 우선합니다.";
    whole_file: "whole file", "整个文件", "整個檔案", "ファイル全体", "전체 파일";
    patch_removed: "removed", "已移除", "已移除", "削除", "제거됨";
    badge_conflict: "CONFLICT", "冲突", "衝突", "競合", "충돌";
    no_description: "(no description)", "（无描述）", "（無說明）", "（説明なし）", "(설명 없음)";
    no_mod_match: "No mods match the filter.", "没有符合筛选条件的模组。", "沒有符合篩選條件的模組。", "条件に合うMODはありません。", "필터와 일치하는 모드가 없습니다.";
    badge_junction: "JUNCTION", "目录联接", "目錄連接", "ジャンクション", "정션";
    badge_hardlink: "HARDLINK", "硬链接", "硬連結", "ハードリンク", "하드 링크";
    badge_copy: "COPY", "副本", "副本", "コピー", "복사본";
    in_game_folder: "IN GAME MODS FOLDER", "游戏模组文件夹中", "遊戲模組資料夾中", "ゲームのMODフォルダー内", "게임 모드 폴더에 있음";
    nothing_linked: "   Nothing linked yet. Tick mods and press Launch.", "   尚未链接任何内容。勾选模组后按“启动游戏”。", "   尚未連結任何內容。勾選模組後按「啟動遊戲」。", "   まだ何もリンクされていません。MODにチェックを入れて「ゲーム起動」を押してください。", "   아직 링크된 항목이 없습니다. 모드를 체크하고 '게임 실행'을 누르세요.";
    ticked_off_hover: "Ticked off: removed from the game's mods folder on Launch.", "已取消勾选：启动时会从游戏的模组文件夹中移除。", "已取消勾選：啟動時會從遊戲的模組資料夾中移除。", "チェックを外したため、起動時にゲームのMODフォルダーから削除されます。", "체크 해제됨: 게임 실행 시 게임의 모드 폴더에서 제거됩니다.";
    badge_on_launch: "ON LAUNCH", "启动时", "啟動時", "起動時", "실행 시";
    on_launch_hover: "Linked when you press Launch. The first time, tick it in the game's MODS menu and restart.", "按“启动游戏”时链接。首次使用时，请在游戏的 MODS 菜单中勾选并重启游戏。", "按「啟動遊戲」時連結。首次使用時，請在遊戲的 MODS 選單中勾選並重新啟動遊戲。", "「ゲーム起動」を押すとリンクされます。初回はゲームの MODS メニューでチェックして再起動してください。", "'게임 실행'을 누르면 링크됩니다. 처음에는 게임의 MODS 메뉴에서 체크한 뒤 재시작하세요.";
    conflicts_header: "CONFLICTS", "冲突", "衝突", "競合", "충돌";
    no_conflicts: "   No conflicts between the mods that are on.", "   已启用的模组之间没有冲突。", "   已啟用的模組之間沒有衝突。", "   有効なMODの間に競合はありません。", "   활성화된 모드 간에 충돌이 없습니다.";
    how_it_works: "HOW IT WORKS", "使用说明", "使用說明", "使い方", "사용 방법";
    help_drop_mod: "Drop a .zip or mod folder onto this window to add it to the mods folder.", "将 .zip 或模组文件夹拖到此窗口，即可添加到模组文件夹。", "將 .zip 或模組資料夾拖到此視窗，即可加入模組資料夾。", ".zip かMODフォルダーをこのウィンドウにドロップすると、MODフォルダーに追加されます。", ".zip 또는 모드 폴더를 이 창에 끌어다 놓으면 모드 폴더에 추가됩니다.";
    help_tick: "Tick a mod and press Launch to link it into the game.", "勾选模组并按“启动游戏”，即可链接到游戏中。", "勾選模組並按「啟動遊戲」，即可連結到遊戲中。", "MODにチェックを入れて「ゲーム起動」を押すと、ゲームにリンクされます。", "모드를 체크하고 '게임 실행'을 누르면 게임에 링크됩니다.";
    help_select: "Click a row to select it, with Shift or Ctrl for more. Right-click to edit, find or delete it.", "点击一行即可选中，按住 Shift 或 Ctrl 可多选。右键可编辑、查找或删除。", "點一下列即可選取，按住 Shift 或 Ctrl 可多選。按右鍵可編輯、尋找或刪除。", "行をクリックで選択、Shift や Ctrl で複数選択できます。右クリックで編集、場所の表示、削除ができます。", "행을 클릭해 선택하고 Shift 또는 Ctrl로 여러 개를 선택하세요. 오른쪽 클릭으로 편집, 위치 열기, 삭제를 할 수 있습니다.";
    help_first_tick: "A mod linked for the first time must be ticked once in the game's MODS menu, then restart the game.", "首次链接的模组必须在游戏的 MODS 菜单中勾选一次，然后重启游戏。", "首次連結的模組必須在遊戲的 MODS 選單中勾選一次，然後重新啟動遊戲。", "初めてリンクしたMODは、ゲームの MODS メニューで一度チェックしてから、ゲームを再起動してください。", "처음 링크한 모드는 게임의 MODS 메뉴에서 한 번 체크한 다음 게임을 재시작해야 합니다.";
    help_load_order: "Load order is set in the game's MODS menu: the mod lower in that list wins a conflict.", "加载顺序在游戏的 MODS 菜单中设置：冲突时以列表中靠下的模组为准。", "載入順序在遊戲的 MODS 選單中設定：衝突時以清單中較下方的模組為準。", "読み込み順はゲームの MODS メニューで設定します。競合した場合は一覧で下にあるMODが優先されます。", "로드 순서는 게임의 MODS 메뉴에서 설정합니다. 충돌 시 목록에서 아래에 있는 모드가 우선합니다.";

    // Profiles.
    profile: "PROFILE", "配置档", "設定檔", "プロファイル", "프로필";
    profiles_unreadable: "profiles.json could not be read", "无法读取 profiles.json", "無法讀取 profiles.json", "profiles.json を読み込めませんでした", "profiles.json을 읽을 수 없습니다";
    profile_hover: "Each profile keeps its own ticks. Launch applies the one shown.", "每个配置档保存各自的勾选状态。启动时应用当前显示的配置档。", "每個設定檔各自保存勾選狀態。啟動時套用目前顯示的設定檔。", "プロファイルごとにチェック状態を保存します。起動時は表示中のものが適用されます。", "각 프로필은 자체 체크 상태를 저장합니다. 실행 시 표시된 프로필이 적용됩니다.";
    new: "New…", "新建…", "新增…", "新規…", "새로 만들기…";
    new_hover: "A new profile with the same ticks as this one", "新建一个与当前勾选状态相同的配置档", "新增一個與目前勾選狀態相同的設定檔", "現在と同じチェック状態の新しいプロファイルを作ります", "현재와 같은 체크 상태의 새 프로필";
    rename_more: "Rename…", "重命名…", "重新命名…", "名前を変更…", "이름 바꾸기…";
    delete_more: "Delete…", "删除…", "刪除…", "削除…", "삭제…";
    delete_profile_hover: "Delete this profile. The mods are kept.", "删除此配置档。模组会保留。", "刪除此設定檔。模組會保留。", "このプロファイルを削除します。MODは残ります。", "이 프로필을 삭제합니다. 모드는 유지됩니다.";
    only_profile: "The only profile can't be deleted", "唯一的配置档无法删除", "唯一的設定檔無法刪除", "最後のプロファイルは削除できません", "유일한 프로필은 삭제할 수 없습니다";
    new_profile: "New profile", "新建配置档", "新增設定檔", "新しいプロファイル", "새 프로필";
    create: "Create", "创建", "建立", "作成", "만들기";
    rename: "Rename", "重命名", "重新命名", "名前を変更", "이름 바꾸기";
    ticks_lost: "Its ticks are lost. The mods are kept.", "它的勾选状态会丢失。模组会保留。", "它的勾選狀態會遺失。模組會保留。", "チェック状態は失われます。MODは残ります。", "체크 상태가 사라집니다. 모드는 유지됩니다.";
    profile_name: "Profile name", "配置档名称", "設定檔名稱", "プロファイル名", "프로필 이름";
    type_a_name: "Type a name.", "请输入名称。", "請輸入名稱。", "名前を入力してください。", "이름을 입력하세요.";
    name_too_long: "That name is too long.", "名称太长。", "名稱太長。", "名前が長すぎます。", "이름이 너무 깁니다.";
    name_taken: "There is already a profile with that name.", "已存在同名的配置档。", "已有同名的設定檔。", "同じ名前のプロファイルがあります。", "같은 이름의 프로필이 이미 있습니다.";

    // User files: translations (.po) and music (.mp3, .ogg, .wav).
    panel_translations: "TRANSLATIONS", "翻译", "翻譯", "翻訳", "번역";
    panel_music: "MUSIC", "音乐", "音樂", "音楽", "음악";
    drop_translation: "Drop a .po translation onto this window to add it.", "将 .po 翻译文件拖到此窗口即可添加。", "將 .po 翻譯檔拖到此視窗即可新增。", ".po 翻訳ファイルをこのウィンドウにドロップすると追加できます。", ".po 번역 파일을 이 창에 끌어다 놓으면 추가됩니다.";
    no_translation_match: "No translations match the filter.", "没有符合筛选条件的翻译。", "沒有符合篩選條件的翻譯。", "条件に合う翻訳はありません。", "필터와 일치하는 번역이 없습니다.";
    play_in: "Play in", "播放场合", "播放場合", "再生する場所", "재생 위치";
    play_in_old_game: "Needs game version 0.7.10 or newer.", "需要游戏版本 0.7.10 或更新版本。", "需要遊戲版本 0.7.10 或更新版本。", "ゲームバージョン 0.7.10 以降が必要です。", "게임 버전 0.7.10 이상이 필요합니다.";
    place_anywhere: "Anywhere", "任何场合", "任何場合", "どこでも", "어디서나";
    place_menu: "Title screen", "标题画面", "標題畫面", "タイトル画面", "타이틀 화면";
    place_base: "Base", "基地", "基地", "基地", "기지";
    place_combat: "Sorties", "出击", "出擊", "出撃中", "출격";
    drop_music: "Drop an .ogg, .wav or .mp3 song onto this window to add it.", "将 .ogg、.wav 或 .mp3 歌曲拖到此窗口即可添加。", "將 .ogg、.wav 或 .mp3 歌曲拖到此視窗即可新增。", ".ogg、.wav、.mp3 の曲をこのウィンドウにドロップすると追加できます。", ".ogg, .wav 또는 .mp3 노래를 이 창에 끌어다 놓으면 추가됩니다.";
    no_music_match: "No music matches the filter.", "没有符合筛选条件的音乐。", "沒有符合篩選條件的音樂。", "条件に合う音楽はありません。", "필터와 일치하는 음악이 없습니다.";
    col_language: "LANGUAGE", "语言", "語言", "言語", "언어";
    file_off: "Not in the game. Tick the box to add it.", "不在游戏中。勾选即可添加。", "不在遊戲中。勾選即可新增。", "ゲームに入っていません。チェックすると追加します。", "게임에 없습니다. 체크하면 추가됩니다.";
    file_linked: "In the game. Untick the box to take it out.", "已在游戏中。取消勾选即可移出。", "已在遊戲中。取消勾選即可移出。", "ゲームに入っています。チェックを外すと取り除きます。", "게임에 있습니다. 체크를 해제하면 제거됩니다.";
    file_in_game: "Put in the game's user-dropbox folder by hand. Unticking moves it into your User Dropbox folder.", "手动放入游戏 user-dropbox 文件夹的文件。取消勾选会将其移到你的 User Dropbox 文件夹。", "手動放入遊戲 user-dropbox 資料夾的檔案。取消勾選會將其移到你的 User Dropbox 資料夾。", "ゲームの user-dropbox フォルダーに手動で入れたファイルです。チェックを外すと User Dropbox フォルダーに移します。", "게임의 user-dropbox 폴더에 직접 넣은 파일입니다. 체크를 해제하면 User Dropbox 폴더로 이동합니다.";
    help_drop_translation: "Drop a .po onto this window to add it. A file of the same name replaces the old one.", "将 .po 拖到此窗口即可添加。同名文件会替换旧文件。", "將 .po 拖到此視窗即可新增。同名檔案會取代舊檔案。", ".po をこのウィンドウにドロップすると追加されます。同じ名前のファイルは置き換えられます。", ".po 파일을 이 창에 끌어다 놓으면 추가됩니다. 같은 이름의 파일은 기존 파일을 대체합니다.";
    help_tick_translation: "A tick takes effect at once, with the game closed.", "勾选在游戏关闭时立即生效。", "勾選在遊戲關閉時立即生效。", "チェックはゲームを閉じていればすぐに反映されます。", "게임이 닫혀 있으면 체크가 즉시 적용됩니다.";
    help_pick_language: "Then pick the language in the game, under SETTINGS > GAMEPLAY > LANGUAGE.", "然后在游戏的 SETTINGS > GAMEPLAY > LANGUAGE 中选择语言。", "然後在遊戲的 SETTINGS > GAMEPLAY > LANGUAGE 中選擇語言。", "その後、ゲームの SETTINGS > GAMEPLAY > LANGUAGE で言語を選びます。", "그다음 게임의 SETTINGS > GAMEPLAY > LANGUAGE에서 언어를 선택하세요.";
    help_drop_music: "Drop an .ogg, .wav or .mp3 onto this window to add it. New music switches on by default.", "将 .ogg、.wav 或 .mp3 拖到此窗口即可添加。新添加的音乐默认启用。", "將 .ogg、.wav 或 .mp3 拖到此視窗即可新增。新增的音樂預設啟用。", ".ogg、.wav、.mp3 をこのウィンドウにドロップすると追加されます。追加した音楽は既定で有効になります。", ".ogg, .wav 또는 .mp3를 이 창에 끌어다 놓으면 추가됩니다. 새 음악은 기본적으로 켜집니다.";
    help_replace_music: "A tick takes effect at once, with the game closed. A file of the same name replaces the old one.", "勾选在游戏关闭时立即生效。同名文件会替换旧文件。", "勾選在遊戲關閉時立即生效。同名檔案會取代舊檔案。", "チェックはゲームを閉じていればすぐに反映されます。同じ名前のファイルは置き換えられます。", "게임이 닫혀 있으면 체크가 즉시 적용됩니다. 같은 이름의 파일은 기존 파일을 대체합니다.";
    help_place_music: "Right-click a song to have it play only on the title screen, at the base or in sorties.", "右键点击歌曲，可设为只在标题画面、基地或出击时播放。", "在歌曲上按右鍵，可設為只在標題畫面、基地或出擊時播放。", "曲を右クリックすると、タイトル画面、基地、出撃中のいずれかだけで再生するように設定できます。", "노래를 마우스 오른쪽 버튼으로 클릭하면 타이틀 화면, 기지 또는 출격 중에만 재생되도록 설정할 수 있습니다.";
    help_play_music: "Then press , in the game until it says MY MUSIC; . plays the next song.", "然后在游戏中按 , 直到显示 MY MUSIC；按 . 播放下一首。", "然後在遊戲中按 , 直到顯示 MY MUSIC；按 . 播放下一首。", "その後、ゲーム内で , を押して MY MUSIC に切り替えます。. で次の曲へ。", "그다음 게임에서 , 를 눌러 MY MUSIC이 나올 때까지 전환하세요. . 로 다음 곡을 재생합니다.";
    dropbox_folder: "USER DROPBOX FOLDER", "User Dropbox 文件夹", "User Dropbox 資料夾", "User Dropbox フォルダー", "User Dropbox 폴더";
    dropbox_folder_hover: "Choose the folder your translations and music are in", "选择存放翻译和音乐的文件夹", "選擇存放翻譯和音樂的資料夾", "翻訳と音楽があるフォルダーを選びます", "번역과 음악이 있는 폴더를 선택합니다";
    default_dropbox_hover: "Use the user_dropbox folder beside the manager", "使用管理器旁边的 user_dropbox 文件夹", "使用管理器旁邊的 user_dropbox 資料夾", "マネージャーと同じ場所の user_dropbox フォルダーを使います", "매니저 옆의 user_dropbox 폴더를 사용합니다";
    choose_dropbox_dialog: "Choose the folder your translations and music are in", "选择存放翻译和音乐的文件夹", "選擇存放翻譯和音樂的資料夾", "翻訳と音楽があるフォルダーを選択", "번역과 음악이 있는 폴더 선택";
    close_before_user_files: "Close the game before switching translations or music.", "切换翻译或音乐前请先关闭游戏。", "切換翻譯或音樂前請先關閉遊戲。", "翻訳や音楽を切り替える前にゲームを閉じてください。", "번역이나 음악을 전환하기 전에 게임을 닫으세요.";
    games_own_dropbox_folder: "That is the game's own user-dropbox folder. Choose another one.", "这是游戏自身的 user-dropbox 文件夹，请另选一个。", "這是遊戲本身的 user-dropbox 資料夾，請另選一個。", "そこはゲーム本体の user-dropbox フォルダーです。別の場所を選んでください。", "그곳은 게임 자체의 user-dropbox 폴더입니다. 다른 폴더를 선택하세요.";

    // Custom pilots.
    drop_pilot: "Drop a .glb onto this window to add a pilot.", "将 .glb 拖到此窗口即可添加驾驶员。", "將 .glb 拖到此視窗即可新增駕駛員。", ".glb をこのウィンドウにドロップするとパイロットを追加できます。", ".glb 파일을 이 창에 끌어다 놓으면 파일럿이 추가됩니다.";
    no_pilot_match: "No pilots match the filter.", "没有符合筛选条件的驾驶员。", "沒有符合篩選條件的駕駛員。", "条件に合うパイロットはいません。", "필터와 일치하는 파일럿이 없습니다.";
    badge_unsaved: "UNSAVED", "未保存", "未儲存", "未保存", "저장 안 됨";
    badge_added_in_game: "ADDED IN GAME", "游戏内添加", "遊戲內新增", "ゲーム内で追加", "게임에서 추가됨";
    pilot_off: "Not in the game. Tick the box to add it.", "不在游戏中。勾选即可添加。", "不在遊戲中。勾選即可新增。", "ゲームに入っていません。チェックすると追加します。", "게임에 없습니다. 체크하면 추가됩니다.";
    pilot_linked: "Linked into the game. Untick the box to take it out.", "已链接到游戏中。取消勾选即可移出。", "已連結到遊戲中。取消勾選即可移出。", "ゲームにリンク中です。チェックを外すと取り除きます。", "게임에 링크되어 있습니다. 체크를 해제하면 제거됩니다.";
    pilot_in_game: "Added from the game's menu. Unticking moves it into your pilots folder.", "由游戏菜单添加。取消勾选会将其移到你的驾驶员文件夹。", "由遊戲選單新增。取消勾選會將其移到你的駕駛員資料夾。", "ゲームのメニューから追加されました。チェックを外すとパイロットフォルダーに移します。", "게임 메뉴에서 추가되었습니다. 체크를 해제하면 파일럿 폴더로 이동합니다.";
    help_drop_pilot: "Drop a .glb onto this window to add it.", "将 .glb 拖到此窗口即可添加。", "將 .glb 拖到此視窗即可新增。", ".glb をこのウィンドウにドロップすると追加されます。", ".glb 파일을 이 창에 끌어다 놓으면 추가됩니다.";
    help_preview_pilot: "Click a row to preview it, with Shift or Ctrl to select more. Right-click to find or delete it.", "点击一行即可预览，按住 Shift 或 Ctrl 可多选。右键可查找或删除。", "點一下列即可預覽，按住 Shift 或 Ctrl 可多選。按右鍵可尋找或刪除。", "行をクリックでプレビュー、Shift や Ctrl で複数選択できます。右クリックで場所の表示や削除ができます。", "행을 클릭하면 미리 보기하고 Shift 또는 Ctrl로 여러 개를 선택할 수 있습니다. 오른쪽 클릭으로 위치 열기나 삭제를 할 수 있습니다.";
    help_tick_pilot: "A tick takes effect at once, with the game closed.", "勾选在游戏关闭时立即生效。", "勾選在遊戲關閉時立即生效。", "チェックはゲームを閉じていればすぐに反映されます。", "게임이 닫혀 있으면 체크가 즉시 적용됩니다.";
    help_pick_character: "Pick which character the pilot replaces in the game, under MODS > CUSTOM PILOTS.", "在游戏的 MODS > CUSTOM PILOTS 中选择驾驶员要替换的角色。", "在遊戲的 MODS > CUSTOM PILOTS 中選擇駕駛員要取代的角色。", "どのキャラクターと差し替えるかは、ゲームの MODS > CUSTOM PILOTS で選びます。", "파일럿이 대체할 캐릭터는 게임의 MODS > CUSTOM PILOTS에서 선택합니다.";
    click_pilot: "Click a pilot to preview it.", "点击驾驶员即可预览。", "點一下駕駛員即可預覽。", "パイロットをクリックするとプレビューします。", "파일럿을 클릭하면 미리 볼 수 있습니다.";
    profile_image: "PROFILE IMAGE", "头像", "頭像", "プロフィール画像", "프로필 이미지";
    preview_controls: "  Drag to rotate · scroll to zoom · right-drag to move · double-click to reset", "  拖动旋转 · 滚轮缩放 · 右键拖动平移 · 双击重置", "  拖曳旋轉 · 滾輪縮放 · 右鍵拖曳平移 · 按兩下重設", "  ドラッグで回転 · スクロールで拡大縮小 · 右ドラッグで移動 · ダブルクリックでリセット", "  끌어서 회전 · 스크롤로 확대/축소 · 오른쪽 끌기로 이동 · 두 번 클릭으로 초기화";
    background: "BACKGROUND", "背景设定", "背景設定", "背景設定", "배경 설정";
    fix_by_hand: "Fix the file by hand. The manager won't write over it.", "请手动修复该文件。管理器不会覆盖它。", "請手動修復該檔案。管理器不會覆寫它。", "ファイルを手動で直してください。マネージャーは上書きしません。", "파일을 직접 수정하세요. 매니저는 이 파일을 덮어쓰지 않습니다.";
    background_hint: "Who this pilot is and how they talk, for the game's AI chat.", "这位驾驶员是谁、说话方式如何，供游戏的 AI 聊天使用。", "這位駕駛員是誰、說話方式如何，供遊戲的 AI 聊天使用。", "このパイロットの人物像や話し方。ゲームのAIチャットで使われます。", "이 파일럿의 인물상과 말투로, 게임의 AI 채팅에 사용됩니다.";

    // A custom pilot's flying and fighting style.
    fighting_style: "FIGHTING STYLE", "战斗风格", "戰鬥風格", "戦闘スタイル", "전투 스타일";
    pilot_style_applies: "Applies to the recruit this pilot replaces. In multiplayer, the host's file decides.", "适用于此驾驶员所替换的新兵。多人游戏中以房主的文件为准。", "適用於此駕駛員所取代的新兵。多人遊戲中以房主的檔案為準。", "このパイロットが置き換える新兵に適用されます。マルチプレイではホストのファイルが優先されます。", "이 파일럿이 대체하는 신병에게 적용됩니다. 멀티플레이에서는 호스트의 파일을 따릅니다.";
    pilot_name: "Name", "名称", "名稱", "名前", "이름";
    pilot_height: "Height", "身高", "身高", "身長", "키";
    fights_at: "Fights at", "交战距离", "交戰距離", "戦う距離", "교전 거리";
    range_class: "Class", "按职级", "依職級", "クラス準拠", "등급 기본";
    range_close: "Close", "近距离", "近距離", "近距離", "근거리";
    range_mid: "Mid", "中距离", "中距離", "中距離", "중거리";
    range_long: "Long", "远距离", "遠距離", "遠距離", "원거리";
    takes_up_sword: "Takes up the sword", "拔刀几率", "拔刀機率", "剣を抜く確率", "검을 뽑을 확률";
    class_default: "Class default", "职级默认", "職級預設", "クラスの既定値", "등급 기본값";
    leave_to_class: "Leave this to the pilot's class", "交给驾驶员职级决定", "交給駕駛員職級決定", "パイロットのクラスに任せます", "파일럿 등급에 맡깁니다";
    advanced: "Advanced", "高级", "進階", "詳細設定", "고급";
    flying_and_shooting: "Flying and shooting", "飞行与射击", "飛行與射擊", "飛行と射撃", "비행과 사격";
    sword_values: "Sword", "剑术", "劍術", "剣", "검술";
    lower_is_better: "Lower is better", "越低越好", "越低越好", "低いほど良い", "낮을수록 좋음";
    higher_is_better: "Higher is better", "越高越好", "越高越好", "高いほど良い", "높을수록 좋음";
    span_shortest: "Shortest", "最短", "最短", "最短", "최단";
    span_longest: "Longest", "最长", "最長", "最長", "최장";
    ai_react: "Reaction time", "反应时间", "反應時間", "反応時間", "반응 시간";
    ai_react_help: "Multiplies its reaction times: firing on a new target, reading a charge, raising the shield.", "反应时间的倍率：向新目标开火、识破冲锋、举盾。", "反應時間的倍率：向新目標開火、看破衝鋒、舉盾。", "反応時間の倍率です。新しい目標への射撃、突撃の察知、盾を構える動作に効きます。", "반응 시간 배율입니다. 새 목표 사격, 돌진 간파, 방패 들기에 적용됩니다.";
    ai_aim_turn: "Aim speed", "瞄准速度", "瞄準速度", "照準速度", "조준 속도";
    ai_aim_turn_help: "Multiplies how fast its aim swings onto a target (110 degrees a second at 1).", "瞄准转向目标的速度倍率（1 时为每秒 110 度）。", "瞄準轉向目標的速度倍率（1 時為每秒 110 度）。", "照準が目標へ向く速さの倍率です（1 で毎秒 110 度）。", "조준이 목표로 돌아가는 속도 배율입니다(1일 때 초당 110도).";
    ai_wobble: "Aim tremor", "瞄准抖动", "瞄準晃動", "照準のぶれ", "조준 떨림";
    ai_wobble_help: "Multiplies the aim's tremor (1.1 degrees at 1).", "瞄准抖动的倍率（1 时为 1.1 度）。", "瞄準晃動的倍率（1 時為 1.1 度）。", "照準の震えの倍率です（1 で 1.1 度）。", "조준 떨림 배율입니다(1일 때 1.1도).";
    ai_spread: "Extra spread", "额外散布", "額外散布", "追加の拡散", "추가 탄퍼짐";
    ai_spread_help: "Extra spread on every shot, in radians, on top of the gun's own.", "每次射击在枪械自身之外增加的散布（弧度）。", "每次射擊在槍械本身之外增加的散布（弧度）。", "銃本来の拡散に加えて、1発ごとに足される拡散（ラジアン）です。", "총 자체의 탄퍼짐에 더해 매 발에 추가되는 탄퍼짐(라디안)입니다.";
    ai_lead_err: "Lead error", "提前量误差", "前置量誤差", "偏差射撃の誤差", "예측 사격 오차";
    ai_lead_err_help: "A per-target aim error, in radians: leading a target badly.", "每个目标的瞄准误差（弧度）：提前量打得差。", "每個目標的瞄準誤差（弧度）：前置量抓得差。", "目標ごとの照準誤差（ラジアン）です。偏差射撃が下手になります。", "목표마다 생기는 조준 오차(라디안)로, 예측 사격이 서툴러집니다.";
    ai_fire_cone: "Fire cone", "开火角度", "開火角度", "射撃許容角", "사격 허용각";
    ai_fire_cone_help: "Degrees its aim may be off the target before it fires. Lower wastes fewer rounds.", "开火时瞄准允许偏离目标的角度。越低浪费弹药越少。", "開火時瞄準容許偏離目標的角度。越低浪費彈藥越少。", "照準が目標からこの角度以内なら撃ちます。小さいほど無駄弾が減ります。", "조준이 목표에서 이 각도 안이면 발사합니다. 낮을수록 낭비되는 탄이 적습니다.";
    ai_poor_pick: "Poor target pick", "误选目标", "誤選目標", "目標の選び損ね", "목표 선정 실수";
    ai_poor_pick_help: "Chance a new target is just whatever is nearby, not the best one.", "新目标只是附近任意一个而非最佳目标的几率。", "新目標只是附近任意一個而非最佳目標的機率。", "最適な目標ではなく、近くのものを適当に狙う確率です。", "가장 좋은 목표가 아니라 근처의 아무 목표나 고를 확률입니다.";
    ai_steer: "Formation pull", "编队归位", "編隊歸位", "編隊への復帰力", "편대 복귀력";
    ai_steer_help: "Multiplies the pull back to its place in formation.", "返回编队位置的力度倍率。", "返回編隊位置的力度倍率。", "編隊の定位置へ戻る力の倍率です。", "편대 내 자기 위치로 돌아가는 힘의 배율입니다.";
    ai_damp: "Formation damping", "编队阻尼", "編隊阻尼", "編隊の減衰", "편대 감쇠";
    ai_damp_help: "Multiplies formation damping: under 1 it overshoots its place.", "编队阻尼倍率：低于 1 会冲过自己的位置。", "編隊阻尼倍率：低於 1 會衝過自己的位置。", "編隊の減衰の倍率です。1 未満では定位置を行き過ぎます。", "편대 감쇠 배율입니다. 1 미만이면 자기 위치를 지나칩니다.";
    ai_drift: "Wander", "游移", "游移", "ふらつき", "배회";
    ai_drift_help: "Multiplies its wander round its place, and how far it strays from its fight spot.", "在自身位置周围游移以及偏离交战点距离的倍率。", "在自身位置周圍游移以及偏離交戰點距離的倍率。", "定位置まわりのふらつきと、戦闘位置から離れる距離の倍率です。", "제자리 주변의 배회와 전투 위치에서 벗어나는 거리의 배율입니다.";
    ai_fight_accel: "Combat acceleration", "交战加速度", "交戰加速度", "戦闘中の加速", "전투 가속";
    ai_fight_accel_help: "Multiplies its acceleration moving about the fight.", "战斗中移动加速度的倍率。", "戰鬥中移動加速度的倍率。", "戦闘中に動き回る際の加速度の倍率です。", "전투 중 이동 가속도 배율입니다.";
    ai_order_lag: "Order lag", "跟令延迟", "跟令延遲", "指示への遅れ", "지시 지연";
    ai_order_lag_help: "Seconds before it follows the lead's change of movement mode.", "长机切换移动模式后，跟随前的延迟秒数。", "長機切換移動模式後，跟隨前的延遲秒數。", "隊長が移動モードを変えてから従うまでの秒数です。", "편대장이 이동 모드를 바꾼 뒤 따르기까지 걸리는 시간(초)입니다.";
    ai_hesitate: "Hesitation", "迟疑", "遲疑", "ためらい", "망설임";
    ai_hesitate_help: "Chance a second, while fighting, of a muddled 0.6-1.6 s stall.", "战斗中每秒发生 0.6-1.6 秒慌乱停滞的几率。", "戰鬥中每秒發生 0.6-1.6 秒慌亂停滯的機率。", "戦闘中、毎秒この確率で 0.6-1.6 秒まごつきます。", "전투 중 초당 이 확률로 0.6-1.6초 동안 허둥댑니다.";
    ai_freeze: "Grappler freeze", "抓击级面前僵直", "抓擊級面前僵直", "要撃級への硬直", "요격급 앞 경직";
    ai_freeze_help: "The same stall chance while a Grappler-class is near its target.", "目标附近有要击级时发生同样停滞的几率。", "目標附近有要擊級時發生同樣停滯的機率。", "目標の近くに要撃級がいるときの硬直確率です。", "목표 근처에 요격급이 있을 때 같은 경직이 일어날 확률입니다.";
    ai_fidget: "Weaving", "蛇行机动", "蛇行機動", "蛇行", "위빙";
    ai_fidget_help: "Multiplies the weave round its flank spot (scripted story pilots only). Style, not skill.", "围绕侧翼位置蛇行的倍率（仅限剧情脚本驾驶员）。属于风格，并非技术。", "圍繞側翼位置蛇行的倍率（僅限劇情腳本駕駛員）。屬於風格，並非技術。", "側面位置まわりの蛇行の倍率です（ストーリーの脚本パイロットのみ）。腕ではなく癖です。", "측면 위치 주변의 위빙 배율입니다(스토리 연출 파일럿만 해당). 실력이 아닌 스타일입니다.";
    ai_dash: "Charge dodge", "闪避冲锋", "閃避衝鋒", "突撃回避", "돌진 회피";
    ai_dash_help: "Chance it dashes out of a Destroyer-class charge it has read.", "识破突击级冲锋后冲刺躲开的几率。", "看破突擊級衝鋒後衝刺躲開的機率。", "察知した突撃級の突撃をダッシュで避ける確率です。", "간파한 돌격급 돌진을 대시로 피할 확률입니다.";
    ai_qd_chain: "Dash chain", "连续瞬冲", "連續瞬衝", "クイックダッシュ連続数", "퀵 대시 연속";
    ai_qd_chain_help: "Quick dashes chained in one evasion.", "一次回避中连续发动的快速冲刺次数。", "一次迴避中連續發動的快速衝刺次數。", "1回の回避でつなぐクイックダッシュの数です。", "한 번의 회피에서 이어서 쓰는 퀵 대시 횟수입니다.";
    ai_qd_combat: "Combat dashes", "战斗侧冲", "戰鬥側衝", "戦闘中の横ダッシュ", "전투 측면 대시";
    ai_qd_combat_help: "Sideways quick-dashes a second with BETA within 110 m. Each costs propellant.", "BETA 在 110 米内时每秒的侧向快速冲刺次数。每次消耗推进剂。", "BETA 在 110 公尺內時每秒的側向快速衝刺次數。每次消耗推進劑。", "110 m 以内に BETA がいるときの毎秒の横クイックダッシュ回数です。推進剤を消費します。", "110m 안에 BETA가 있을 때 초당 측면 퀵 대시 횟수입니다. 추진제를 소모합니다.";
    ai_jink: "Slam dodge", "闪避重击", "閃避重擊", "叩きつけ回避", "내려치기 회피";
    ai_jink_help: "Multiplies its chance of reading a Grappler-class slam and jinking clear.", "识破要击级砸击并闪开的几率倍率。", "看破要擊級砸擊並閃開的機率倍率。", "要撃級の叩きつけを読んで避ける確率の倍率です。", "요격급의 내려치기를 읽고 피할 확률의 배율입니다.";
    ai_chaff_at: "Chaff delay", "箔条时机", "干擾絲時機", "チャフの遅れ", "채프 지연";
    ai_chaff_at_help: "Seconds a Laser-class charges on it before it fires chaff.", "被光线级蓄能瞄准后，发射箔条前经过的秒数。", "被光線級蓄能瞄準後，發射干擾絲前經過的秒數。", "光線級の照射準備を受けてからチャフを撒くまでの秒数です。", "광선급이 조준 충전을 시작한 뒤 채프를 쏘기까지의 시간(초)입니다.";
    ai_flank: "Flanking", "侧翼进攻", "側翼進攻", "側面攻撃", "측면 공격";
    ai_flank_help: "Aggressive flanking: its spot wider and further forward (scripted story pilots only). Higher is bolder.", "积极侧翼进攻：站位更宽更靠前（仅限剧情脚本驾驶员）。越高越大胆。", "積極側翼進攻：站位更寬更靠前（僅限劇情腳本駕駛員）。越高越大膽。", "積極的な回り込みで、位置がより広く前になります（ストーリーの脚本パイロットのみ）。高いほど大胆です。", "적극적인 측면 공격으로 위치가 더 넓고 앞쪽이 됩니다(스토리 연출 파일럿만 해당). 높을수록 대담합니다.";
    ai_shake: "Shake-off interval", "甩脱间隔", "甩脫間隔", "振り払いの間隔", "떨쳐내기 간격";
    ai_shake_help: "Multiplies the time between the dodges that shake off clinging Tank-class.", "甩掉缠身战车级的闪避动作间隔倍率。", "甩掉纏身戰車級的閃避動作間隔倍率。", "取り付いた戦車級を振り払う回避の間隔の倍率です。", "달라붙은 전차급을 떨쳐내는 회피 동작 사이 시간의 배율입니다.";
    ai_guard: "Covering fire", "掩护射击", "掩護射擊", "援護射撃", "엄호 사격";
    ai_guard_help: "Shots a second it spends shooting Tank-class off a flight mate they cling to.", "每秒用于射掉缠住队友的战车级的射击次数。", "每秒用於射掉纏住隊友的戰車級的射擊次數。", "僚機に取り付いた戦車級を撃ち落とすための毎秒の射撃数です。", "아군에게 달라붙은 전차급을 떼어내기 위한 초당 사격 수입니다.";
    ai_hd: "Hard dash skill", "强力冲刺技巧", "強力衝刺技巧", "ハードダッシュの巧さ", "하드 대시 숙련";
    ai_hd_help: "How well it uses the HARD DASH: at the right moments, with fuel kept back.", "运用 HARD DASH 的熟练度：时机恰当并保留燃料。", "運用 HARD DASH 的熟練度：時機恰當並保留燃料。", "HARD DASH の使いこなしです。好機に使い、燃料を残します。", "HARD DASH를 얼마나 잘 쓰는지입니다. 알맞은 때에 쓰고 연료를 남깁니다.";
    ai_reverse: "Reverse firing", "倒飞射击", "倒飛射擊", "後ろ向き射撃", "후진 사격";
    ai_reverse_help: "Chance a look that, on a strike pass with BETA behind it, it turns and flies on backwards, firing.", "掠袭时 BETA 在身后，每次判断时转身倒飞射击的几率。", "掠襲時 BETA 在身後，每次判斷時轉身倒飛射擊的機率。", "一撃離脱で背後に BETA がいるとき、反転して後ろ向きに飛びながら撃つ確率です。", "타격 비행 중 뒤에 BETA가 있을 때 몸을 돌려 뒤로 날며 사격할 확률입니다.";
    ai_blind: "Blind turn", "盲目转身", "盲目轉身", "確認なしの反転", "무확인 선회";
    ai_blind_help: "Chance it turns round without checking what's ahead.", "不确认前方情况就转身的几率。", "不確認前方情況就轉身的機率。", "前方を確かめずに反転する確率です。", "앞을 확인하지 않고 돌아설 확률입니다.";
    ai_read: "Read delay", "应对延迟", "應對延遲", "見切りの遅れ", "대응 지연";
    ai_read_help: "Seconds to act on a blow it has read. Also how soon it sees an opening and takes up the blade.", "识破攻击后做出反应的秒数。也决定发现破绽和拔刀的快慢。", "看破攻擊後做出反應的秒數。也決定發現破綻和拔刀的快慢。", "読んだ一撃に対応するまでの秒数です。隙を見つけて剣を抜く速さにも効きます。", "읽은 공격에 대응하기까지의 시간(초)입니다. 빈틈을 보고 검을 뽑는 속도에도 영향을 줍니다.";
    ai_read_p: "Read chance", "识破几率", "看破機率", "見切り確率", "간파 확률";
    ai_read_p_help: "Chance it reads a blow coming at all.", "能识破来袭攻击的几率。", "能看破來襲攻擊的機率。", "来る一撃を読める確率です。", "날아오는 공격을 읽어낼 확률입니다.";
    ai_parry: "Parry chance", "招架几率", "格擋機率", "受け流し確率", "쳐내기 확률";
    ai_parry_help: "Chance it parries a blow it read, rather than guarding or dodging.", "对识破的攻击进行招架（而非格挡或闪避）的几率。", "對看破的攻擊進行格擋（而非防禦或閃避）的機率。", "読んだ一撃を、防御や回避ではなく受け流す確率です。", "읽은 공격을 막거나 피하지 않고 쳐낼 확률입니다.";
    ai_timing: "Timing error", "时机误差", "時機誤差", "タイミング誤差", "타이밍 오차";
    ai_timing_help: "Seconds of error in the timing of its parries, dodges and cuts.", "招架、闪避和斩击时机的误差秒数。", "格擋、閃避和斬擊時機的誤差秒數。", "受け流し、回避、斬撃のタイミングのずれ（秒）です。", "쳐내기, 회피, 베기 타이밍의 오차(초)입니다.";
    ai_whiff: "Misjudged swing", "挥空几率", "揮空機率", "空振り確率", "헛스윙 확률";
    ai_whiff_help: "Chance a second it misjudges the distance and swings from out of reach.", "每秒误判距离、在够不着处挥剑的几率。", "每秒誤判距離、在搆不著處揮劍的機率。", "毎秒この確率で間合いを誤り、届かない位置で振ります。", "초당 이 확률로 거리를 잘못 재 닿지 않는 곳에서 휘두릅니다.";
    ai_space: "Spacing error", "间距误差", "間距誤差", "間合いの誤差", "간격 오차";
    ai_space_help: "Metres of error in the distance it keeps from its foe and in its landings.", "与敌人保持的距离及落点的误差（米）。", "與敵人保持的距離及落點的誤差（公尺）。", "敵との間合いと着地点の誤差（メートル）です。", "적과 유지하는 거리와 착지 지점의 오차(미터)입니다.";
    ai_tell: "Wind-up", "起手时间", "起手時間", "予備動作", "예비 동작";
    ai_tell_help: "Seconds of wind-up before a cut: what a foe reads.", "斩击前的蓄势秒数，也是敌人能识破的部分。", "斬擊前的蓄勢秒數，也是敵人能看破的部分。", "斬る前の予備動作の秒数で、敵に読まれる部分です。", "베기 전 예비 동작 시간(초)으로, 적이 읽어내는 부분입니다.";
    ai_vary: "Angle variety", "出招变化", "出招變化", "太刀筋の変化", "공격 각도 변화";
    ai_vary_help: "Chance a cut comes from another angle than straight down, and how much it circles.", "斩击不从正上方劈下的几率，以及绕行的程度。", "斬擊不從正上方劈下的機率，以及繞行的程度。", "真上以外の角度から斬る確率と、回り込む度合いです。", "바로 위가 아닌 다른 각도에서 벨 확률과 맴도는 정도입니다.";
    ai_tempo: "Time between attacks", "攻击间隔", "攻擊間隔", "攻撃の間隔", "공격 간격";
    ai_tempo_help: "Seconds between its attacks, shortest and longest. Lower means more pressure.", "两次攻击之间的最短和最长秒数。越低压迫越强。", "兩次攻擊之間的最短和最長秒數。越低壓迫越強。", "攻撃の間隔の最短と最長（秒）です。短いほど圧力が増します。", "공격 사이의 최단·최장 시간(초)입니다. 짧을수록 압박이 강해집니다.";
    ai_recover: "Recovery time", "硬直恢复", "硬直恢復", "硬直時間", "회복 시간";
    ai_recover_help: "Multiplies its recovery after a cut, a parry stun or a hit.", "斩击、被招架硬直或受击后的恢复时间倍率。", "斬擊、被格擋硬直或受擊後的恢復時間倍率。", "斬撃後、受け流された硬直、被弾からの立て直し時間の倍率です。", "베기, 쳐내기 경직, 피격 후 회복 시간의 배율입니다.";
    ai_panic: "Panic", "慌乱", "慌亂", "パニック", "공황";
    ai_panic_help: "Chance a second under pressure that it panics: wild swings, or it bolts.", "受压时每秒陷入慌乱的几率：乱挥剑或逃跑。", "受壓時每秒陷入慌亂的機率：亂揮劍或逃跑。", "追い込まれた状態で毎秒この確率でパニックになり、剣を振り回すか逃げ出します。", "압박받는 동안 초당 이 확률로 공황에 빠져 마구 휘두르거나 달아납니다.";
    ai_counter: "Counter chance", "反击几率", "反擊機率", "反撃確率", "반격 확률";
    ai_counter_help: "Chance it cuts straight back after a parry.", "招架后立刻回斩的几率。", "格擋後立刻回斬的機率。", "受け流した直後に斬り返す確率です。", "쳐낸 직후 바로 베어 되받을 확률입니다.";
    ai_tactics: "Fight sense", "战斗直觉", "戰鬥直覺", "戦闘勘", "전투 감각";
    ai_tactics_help: "Choosing its foe and mode. At 75% or more it waits out of a Fort-class's reach for its moment.", "选择敌人和打法的能力。75% 以上会在要塞级攻击范围外等待时机。", "選擇敵人和打法的能力。75% 以上會在要塞級攻擊範圍外等待時機。", "敵と戦い方を選ぶ力です。75% 以上では要塞級の間合いの外で好機を待ちます。", "적과 싸우는 방식을 고르는 능력입니다. 75% 이상이면 요새급의 사거리 밖에서 기회를 기다립니다.";
    ai_pass_err: "Drive-by error", "掠袭误差", "掠襲誤差", "すれ違いの誤差", "통과 베기 오차";
    ai_pass_err_help: "Metres of error in a drive-by's line and height.", "掠过斩击时路线和高度的误差（米）。", "掠過斬擊時路線和高度的誤差（公尺）。", "すれ違いざまの斬撃の進路と高さの誤差（メートル）です。", "지나가며 베는 경로와 높이의 오차(미터)입니다.";
    ai_lunge: "Lunge chance", "突进几率", "突進機率", "踏み込み確率", "돌진 베기 확률";
    ai_lunge_help: "Chance it boosts in over the last metres. Higher is more aggressive.", "最后几米喷射突进的几率。越高越具攻击性。", "最後幾公尺噴射突進的機率。越高越具攻擊性。", "最後の数メートルをブーストで詰める確率です。高いほど攻撃的です。", "마지막 몇 미터를 부스트로 파고들 확률입니다. 높을수록 공격적입니다.";
    ai_feint: "Feint chance", "佯攻几率", "佯攻機率", "フェイント確率", "속임 동작 확률";
    ai_feint_help: "Chance a wind-up is a feint.", "起手动作是虚招的几率。", "起手動作是虛招的機率。", "予備動作がフェイントになる確率です。", "예비 동작이 속임수일 확률입니다.";
    ai_draw: "Draw time", "拔刀时间", "拔刀時間", "抜刀時間", "발도 시간";
    ai_draw_help: "Multiplies the time to draw the blade.", "拔刀所需时间的倍率。", "拔刀所需時間的倍率。", "剣を抜くのにかかる時間の倍率です。", "검을 뽑는 데 걸리는 시간의 배율입니다.";
    save: "Save", "保存", "儲存", "保存", "저장";
    save_pilot_hover: "Write these settings into the pilot's pilot.json", "将这些设置写入驾驶员的 pilot.json", "將這些設定寫入駕駛員的 pilot.json", "この設定をパイロットの pilot.json に書き込みます", "이 설정을 파일럿의 pilot.json에 씁니다";
    revert: "Revert", "还原", "還原", "元に戻す", "되돌리기";
    revert_hover: "Go back to the saved settings", "恢复为已保存的设置", "回復為已儲存的設定", "保存済みの設定に戻します", "저장된 설정으로 되돌립니다";
    close_game_to_save: "Close the game to save.", "关闭游戏后才能保存。", "關閉遊戲後才能儲存。", "保存するにはゲームを閉じてください。", "저장하려면 게임을 닫으세요.";
    not_saved_yet: "Not saved yet.", "尚未保存。", "尚未儲存。", "まだ保存していません。", "아직 저장하지 않았습니다.";

    // Portraits and the model preview.
    portrait_no_folder: "No folder yet. Tick this pilot once, then add portrait.png to it.", "还没有文件夹。先勾选一次此驾驶员，再把 portrait.png 放进去。", "還沒有資料夾。先勾選一次此駕駛員，再把 portrait.png 放進去。", "フォルダーがまだありません。一度チェックしてから portrait.png を入れてください。", "아직 폴더가 없습니다. 이 파일럿을 한 번 체크한 다음 portrait.png를 넣으세요.";
    portrait_missing: "No portrait.png in this pilot's folder.", "此驾驶员的文件夹中没有 portrait.png。", "此駕駛員的資料夾中沒有 portrait.png。", "このパイロットのフォルダーに portrait.png がありません。", "이 파일럿의 폴더에 portrait.png가 없습니다.";
    portrait_unreadable: "Can't open portrait.png. Check that the file can be read.", "无法打开 portrait.png。请检查文件是否可读。", "無法開啟 portrait.png。請檢查檔案是否可讀取。", "portrait.png を開けません。ファイルが読めるか確認してください。", "portrait.png를 열 수 없습니다. 파일을 읽을 수 있는지 확인하세요.";
    portrait_too_large: "portrait.png is too large. Use a PNG up to 2048 × 2048 pixels.", "portrait.png 过大。请使用不超过 2048 × 2048 像素的 PNG。", "portrait.png 過大。請使用不超過 2048 × 2048 像素的 PNG。", "portrait.png が大きすぎます。2048 × 2048 ピクセル以下のPNGを使ってください。", "portrait.png가 너무 큽니다. 최대 2048 × 2048 픽셀의 PNG를 사용하세요.";
    portrait_invalid: "Can't read portrait.png. Replace it with a valid PNG.", "无法读取 portrait.png。请换成有效的 PNG。", "無法讀取 portrait.png。請換成有效的 PNG。", "portrait.png を読み込めません。正しいPNGに差し替えてください。", "portrait.png를 읽을 수 없습니다. 올바른 PNG로 교체하세요.";
    model_unreadable: "the model could not be read", "无法读取模型", "無法讀取模型", "モデルを読み込めませんでした", "모델을 읽을 수 없습니다";
    no_model_file: "No model file.", "没有模型文件。", "沒有模型檔案。", "モデルファイルがありません。", "모델 파일이 없습니다.";
    loading: "Loading…", "加载中…", "載入中…", "読み込み中…", "불러오는 중…";
    model_too_large: "the model is too large for the preview", "模型过大，无法预览", "模型過大，無法預覽", "モデルが大きすぎてプレビューできません", "모델이 너무 커서 미리 볼 수 없습니다";
    model_damaged: "the model file is damaged", "模型文件已损坏", "模型檔案已損毀", "モデルファイルが壊れています", "모델 파일이 손상되었습니다";
    not_glb: "this is not a binary glTF file", "这不是二进制 glTF 文件", "這不是二進位 glTF 檔案", "バイナリ glTF ファイルではありません", "바이너리 glTF 파일이 아닙니다";
    model_files_too_large: "the model is over 64 MiB with its files", "模型及其文件超过 64 MiB", "模型及其檔案超過 64 MiB", "モデルとそのファイルの合計が 64 MiB を超えています", "모델과 그 파일이 64 MiB를 넘습니다";
    model_texture_kind: "a texture is neither PNG nor JPEG", "有贴图既不是 PNG 也不是 JPEG", "有貼圖既不是 PNG 也不是 JPEG", "PNG でも JPEG でもないテクスチャがあります", "PNG도 JPEG도 아닌 텍스처가 있습니다";
    model_bad_number: "the model has a value that is not a number", "模型中有无效的数值", "模型中有無效的數值", "モデルに数値でない値があります", "모델에 숫자가 아닌 값이 있습니다";
    scene_too_big: "the converted model would be over 64 MiB; use one with fewer triangles or textures", "转换后的模型将超过 64 MiB，请使用三角形或贴图更少的模型", "轉換後的模型將超過 64 MiB，請使用三角形或貼圖較少的模型", "変換後のモデルが 64 MiB を超えます。三角形やテクスチャの少ないモデルを使ってください", "변환한 모델이 64 MiB를 넘습니다. 삼각형이나 텍스처가 적은 모델을 사용하세요";
    not_a_scene: "this is not a Godot text scene", "这不是 Godot 文本场景", "這不是 Godot 文字場景", "Godot のテキストシーンではありません", "Godot 텍스트 장면이 아닙니다";
    scene_needs_files: "the scene refers to other files; pick one that holds its meshes itself", "该场景引用了其他文件，请选择网格内置的场景", "該場景參照了其他檔案，請選擇網格內建的場景", "このシーンは他のファイルを参照しています。メッシュを内蔵したシーンを選んでください", "이 장면은 다른 파일을 참조합니다. 메시가 안에 들어 있는 장면을 고르세요";
    choose_model: "Choose a model", "选择模型", "選擇模型", "モデルを選択", "모델 선택";
    model_filter: "Models", "模型", "模型", "モデル", "모델";
    model_row: "Model", "模型", "模型", "モデル", "모델";
    projectile_model_help: "What is drawn for each shot. A .glb or .gltf is converted, so you don't need Godot.", "每发弹体显示的模型。.glb 和 .gltf 会自动转换，无需 Godot。", "每發彈體顯示的模型。.glb 與 .gltf 會自動轉換，不需要 Godot。", "弾として表示するモデルです。.glb と .gltf は自動で変換するので Godot は不要です。", "발사체로 표시할 모델입니다. .glb와 .gltf는 자동으로 변환되므로 Godot이 필요 없습니다.";
    rack_model_help: "The rack on the shoulder. Name objects Missile1, Missile2 and so on to have each leave from its own place.", "肩上的导弹架。将物体命名为 Missile1、Missile2 等，各枚导弹即从各自位置发射。", "肩上的飛彈架。將物件命名為 Missile1、Missile2 等，各枚飛彈即從各自位置發射。", "肩のラックです。オブジェクトを Missile1、Missile2 のように名付けると、それぞれの位置から発射します。", "어깨의 랙입니다. 객체 이름을 Missile1, Missile2처럼 지으면 각 미사일이 제자리에서 발사됩니다.";
    model_scale_label: "Model size", "模型大小", "模型大小", "モデルの大きさ", "모델 크기";
    model_scale_help: "How large the projectile's model is drawn: 1 is its own size.", "弹体模型的显示倍率：1 为原始大小。", "彈體模型的顯示倍率：1 為原始大小。", "弾のモデルの表示倍率です。1 が元の大きさです。", "발사체 모델의 표시 배율입니다. 1이 원래 크기입니다.";
    nose_label: "Model's nose points", "模型头部朝向", "模型頭部朝向", "モデルの先端の向き", "모델 앞부분 방향";
    nose_help: "Where the front of the model points in its file. The model is turned so that it flies nose first. Can be changed until you save.", "模型文件中头部所指的方向。模型会被旋转，使头部朝前飞行。保存前可更改。", "模型檔案中頭部所指的方向。模型會被旋轉，使頭部朝前飛行。儲存前可變更。", "ファイル内でモデルの先端が向いている方向です。先端が前になるように回転します。保存するまで変更できます。", "파일에서 모델 앞부분이 향하는 방향입니다. 앞부분이 앞을 향하도록 회전합니다. 저장하기 전까지 바꿀 수 있습니다.";
    nose_forward: "Forward (-Z)", "前 (-Z)", "前 (-Z)", "前 (-Z)", "앞 (-Z)";
    nose_back: "Back (+Z)", "后 (+Z)", "後 (+Z)", "後ろ (+Z)", "뒤 (+Z)";
    nose_right: "Right (+X)", "右 (+X)", "右 (+X)", "右 (+X)", "오른쪽 (+X)";
    nose_left: "Left (-X)", "左 (-X)", "左 (-X)", "左 (-X)", "왼쪽 (-X)";
    nose_up: "Up (+Y)", "上 (+Y)", "上 (+Y)", "上 (+Y)", "위 (+Y)";
    nose_down: "Down (-Y)", "下 (-Y)", "下 (-Y)", "下 (-Y)", "아래 (-Y)";
    no_model: "None", "无", "無", "なし", "없음";
    model_no_scene: "the model has no scene", "模型中没有场景", "模型中沒有場景", "モデルにシーンがありません", "모델에 장면이 없습니다";
    model_bad_triangle: "the model has a triangle that points outside it", "模型中有三角形引用了超出范围的顶点", "模型中有三角形參照了超出範圍的頂點", "モデルに範囲外を参照する三角形があります", "모델에 범위를 벗어난 정점을 참조하는 삼각형이 있습니다";
    model_no_triangles: "the model has no triangles", "模型中没有三角形", "模型中沒有三角形", "モデルに三角形がありません", "모델에 삼각형이 없습니다";

    // The mod editor.
    preview_model: "Preview model", "预览模型", "預覽模型", "モデルをプレビュー", "모델 미리 보기";
    preview_glb_only: "Preview reads .glb models only.", "只能预览 .glb 模型。", "只能預覽 .glb 模型。", "プレビューできるのは .glb モデルだけです。", "미리 보기는 .glb 모델만 읽습니다.";
    adjust_in_3d: "Adjust in 3D", "在 3D 中调整", "在 3D 中調整", "3D で調整", "3D로 조정";
    adjust_in_3d_help: "Open the model preview and drag the colored arrows to place the alternate fire point.", "打开模型预览，拖动彩色箭头放置副武器发射点。", "開啟模型預覽，拖曳彩色箭頭放置副武器發射點。", "モデルプレビューを開き、色付きの矢印をドラッグして副兵装の発射点を置きます。", "모델 미리 보기를 열고 색깔 있는 화살표를 끌어 보조 사격 지점을 배치합니다.";
    point_tool_controls: "  Drag a colored arrow to move the point · drag elsewhere to rotate · right-drag to pan · scroll to zoom", "  拖动彩色箭头移动发射点 · 拖动其他位置旋转 · 右键拖动平移 · 滚轮缩放", "  拖曳彩色箭頭移動發射點 · 拖曳其他位置旋轉 · 右鍵拖曳平移 · 滾輪縮放", "  色付きの矢印をドラッグして点を移動 · 他をドラッグで回転 · 右ドラッグで移動 · スクロールで拡大縮小", "  색깔 있는 화살표를 끌어 지점 이동 · 다른 곳을 끌어 회전 · 오른쪽 끌기로 이동 · 스크롤로 확대/축소";
    pylon_card: "Back pylon", "背部挂架", "背部掛架", "背部パイロン", "후방 파일런";
    pylon_switch: "Can ride a back pylon", "可挂载在背部挂架上", "可掛載在背部掛架上", "背部パイロンに装備可能", "후방 파일런에 장착 가능";
    pylon_switch_help: "The hangar offers this gun on each back pylon, after the AC Type 87-P.", "机库会在每个背部挂架上提供这把枪，排在 AC 87-P 之后。", "機庫會在每個背部掛架上提供這把槍，排在 AC 87-P 之後。", "ハンガーの左右の背部パイロンで、AC 87式-P の次にこの銃を選べます。", "격납고의 각 후방 파일런에서 AC 87식-P 다음에 이 총을 선택할 수 있습니다.";
    pylon_offset: "Offset", "位置偏移", "位置偏移", "位置のずれ", "위치 오프셋";
    pylon_offset_help: "Moves the gun from where the Type 87 sits on the pylon, in the model's own units.", "以模型自身的单位，把枪从 87 式在挂架上的位置移开。", "以模型自身的單位，把槍從 87 式在掛架上的位置移開。", "パイロン上の87式の位置から銃をずらします。単位はモデル自身のものです。", "파일런에서 87식이 놓이는 위치로부터 총을 옮깁니다. 단위는 모델 자체 단위입니다.";
    pylon_rot: "Rotation", "旋转", "旋轉", "回転", "회전";
    pylon_rot_help: "Turns the gun on the pylon, in degrees about x, y and z.", "在挂架上旋转枪，单位为度，分别绕 x、y、z 轴。", "在掛架上旋轉槍，單位為度，分別繞 x、y、z 軸。", "パイロン上で銃を回転します（x、y、z 軸、度）。", "파일런에서 총을 x, y, z 축 기준으로 돌립니다(도).";
    pylon_scale: "Scale", "缩放", "縮放", "拡大率", "크기";
    pylon_scale_help: "Times the model's size on the pylon.", "模型在挂架上的尺寸倍数。", "模型在掛架上的尺寸倍數。", "パイロン上でのモデルの大きさの倍率です。", "파일런에서의 모델 크기 배율입니다.";
    pylon_adjust_help: "Open the model preview with the gun against the pylon, and drag the colored arrows to move it.", "打开模型预览查看枪与挂架的位置，拖动彩色箭头移动枪。", "開啟模型預覽查看槍與掛架的位置，拖曳彩色箭頭移動槍。", "パイロンに付けた状態でモデルプレビューを開き、色付きの矢印をドラッグして銃を動かします。", "파일런에 붙인 모습으로 모델 미리 보기를 열고, 색깔 있는 화살표를 끌어 총을 옮깁니다.";
    pylon_needs_kit: "Needs the pylon model from the modding kit in the game folder.", "需要游戏文件夹中模组工具包里的挂架模型。", "需要遊戲資料夾中模組工具包裡的掛架模型。", "ゲームフォルダーの MOD キットにあるパイロンのモデルが必要です。", "게임 폴더의 모딩 키트에 있는 파일런 모델이 필요합니다.";
    pylon_tool_controls: "Drag a colored arrow to move the gun · drag elsewhere to rotate · right-drag to pan · scroll to zoom", "拖动彩色箭头移动枪 · 拖动其他位置旋转 · 右键拖动平移 · 滚轮缩放", "拖曳彩色箭頭移動槍 · 拖曳其他位置旋轉 · 右鍵拖曳平移 · 滾輪縮放", "色付きの矢印をドラッグして銃を移動 · 他をドラッグで回転 · 右ドラッグで移動 · スクロールで拡大縮小", "색깔 있는 화살표를 끌어 총 이동 · 다른 곳을 끌어 회전 · 오른쪽 끌기로 이동 · 스크롤로 확대/축소";
    pylon_approximate: "This placement is approximate. Check it in the game.", "此摆放位置仅为近似，请在游戏中确认。", "此擺放位置僅為近似，請在遊戲中確認。", "この配置は目安です。ゲーム内で確認してください。", "이 배치는 근사치입니다. 게임에서 확인하세요.";
    pylon_pivots_unreadable: "the kit's pylon pivots could not be read", "无法读取工具包中的挂架枢轴数据", "無法讀取工具包中的掛架樞軸資料", "キットのパイロンの軸データを読み込めませんでした", "키트의 파일런 축 데이터를 읽을 수 없습니다";
    no_weapon_model: "No .glb to show. The mod may ship only Godot's imported model.", "没有可显示的 .glb。此模组可能只包含 Godot 导入后的模型。", "沒有可顯示的 .glb。此模組可能只包含 Godot 匯入後的模型。", "表示できる .glb がありません。このMODには Godot でインポート済みのモデルしかない可能性があります。", "표시할 .glb가 없습니다. 이 모드는 Godot로 가져온 모델만 포함할 수 있습니다.";
    play: "Play", "播放", "播放", "再生", "재생";
    stop: "Stop", "停止", "停止", "停止", "정지";
    cant_play_games_own: "The game's sounds are packed inside the game, so only your own files can be played.", "游戏自带的声音封装在游戏内部，只能播放你自己的文件。", "遊戲自帶的聲音封裝在遊戲內部，只能播放你自己的檔案。", "ゲームの効果音はゲーム内にまとめられているため、自分で追加したファイルのみ再生できます。", "게임 자체의 소리는 게임 안에 묶여 있어 사용자 파일만 재생할 수 있습니다.";
    sound_missing: "That sound file isn't in the mod.", "模组中没有该声音文件。", "模組中沒有該聲音檔案。", "その音声ファイルはMODにありません。", "그 소리 파일이 모드에 없습니다.";
    no_audio_output: "Can't open an audio output device.", "无法打开音频输出设备。", "無法開啟音訊輸出裝置。", "音声出力デバイスを開けません。", "오디오 출력 장치를 열 수 없습니다.";
    editor_filter: "Filter by mod or item…", "按模组或项目筛选…", "依模組或項目篩選…", "MOD名や項目名で絞り込み…", "모드 또는 항목으로 필터…";
    badge_gun: "GUN", "枪械", "槍械", "銃", "총기";
    badge_shield: "SHIELD", "盾牌", "盾牌", "シールド", "방패";
    badge_rack: "RACK", "挂架", "掛架", "ラック", "랙";
    badge_machine: "MACHINE", "机体", "機體", "機体", "기체";
    badge_beta: "BETA", "BETA", "BETA", "BETA", "BETA";
    badge_pilots: "PILOTS", "驾驶员", "駕駛員", "パイロット", "파일럿";
    pilot_classes: "Pilot classes", "驾驶员职级", "駕駛員職級", "パイロットのクラス", "파일럿 등급";
    set_value: "Set", "设置", "設定", "設定", "설정";
    ace_style_note: "An ACE's blade style (ace_styles) can override these sword values.", "ACE 的剑术风格（ace_styles）可能覆盖这些剑术数值。", "ACE 的劍術風格（ace_styles）可能覆蓋這些劍術數值。", "ACE の剣のスタイル（ace_styles）が、これらの剣の値を上書きすることがあります。", "ACE의 검술 스타일(ace_styles)이 이 검술 값을 덮어쓸 수 있습니다.";
    badge_patch: "PATCH", "补丁", "修補檔", "パッチ", "패치";
    beta_classes: "BETA classes", "BETA 种类", "BETA 種類", "BETA の種類", "BETA 종류";
    beta_body_card: "Health and movement", "生命与机动", "生命與機動", "耐久力と機動", "체력과 기동";
    beta_attack_card: "Attacks", "攻击", "攻擊", "攻撃", "공격";
    beta_multiplayer: "The host runs the BETA. In multiplayer everyone needs the same files, so share your edited mod with the people you play with.", "BETA 由房主运行。多人游戏要求所有人的文件一致，请把修改后的模组分享给一起玩的人。", "BETA 由房主運行。多人遊戲要求所有人的檔案一致，請把修改後的模組分享給一起玩的人。", "BETA はホストが動かします。マルチプレイでは全員が同じファイルを必要とするため、編集したMODは一緒に遊ぶ人と共有してください。", "BETA는 호스트가 구동합니다. 멀티플레이에서는 모두 같은 파일이 필요하므로 편집한 모드를 함께 플레이하는 사람들과 공유하세요.";
    beta_light_rounds: "Light rounds", "轻型弹药", "輕型彈藥", "軽い弾", "경량탄";
    beta_heavy_rounds: "Heavy rounds", "重型弹药", "重型彈藥", "重い弾", "중량탄";
    beta_crest: "Crest", "甲壳冠", "甲殼冠", "外殻冠", "외각 볏";
    beta_front: "Front", "正面", "正面", "正面", "정면";
    beta_flank: "Flank", "侧面", "側面", "側面", "측면";
    beta_back: "Back", "背面", "背面", "背面", "후면";
    beta_legs: "Legs", "腿部", "腿部", "脚部", "다리";
    beta_belly: "Belly", "腹部", "腹部", "腹部", "배";
    beta_hp: "Health", "生命值", "生命值", "耐久力", "체력";
    beta_hp_help: "Hit points. Each one still varies a little around it.", "耐久值。每只个体仍会略有浮动。", "耐久值。每隻個體仍會略有浮動。", "耐久力。個体ごとに少し差があります。", "내구도. 개체마다 조금씩 차이가 납니다.";
    beta_speed: "Speed", "移动速度", "移動速度", "移動速度", "이동 속도";
    beta_speed_help: "How fast it runs.", "奔跑的速度。", "奔跑的速度。", "走る速さです。", "달리는 속도입니다.";
    beta_size: "Size", "体型", "體型", "大きさ", "크기";
    beta_size_help: "Times its model. Its hit volumes and reach follow.", "模型的倍数。受击范围和攻击距离随之改变。", "模型的倍數。受擊範圍和攻擊距離隨之改變。", "モデルの倍率です。当たり判定と攻撃の届く距離も変わります。", "모델의 배율입니다. 피격 범위와 공격 거리도 함께 바뀝니다.";
    beta_turn: "Turn", "转向", "轉向", "旋回", "선회";
    beta_turn_help: "Degrees a second it swings round.", "每秒转向的角度。", "每秒轉向的角度。", "1秒間に向きを変える角度（度）です。", "초당 방향을 바꾸는 각도(도)입니다.";
    beta_turn_slow: "Turn when slow", "低速转向", "低速轉向", "低速時の旋回", "저속 선회";
    beta_turn_slow_help: "Degrees a second its charge turns at a crawl.", "冲锋低速时每秒转向的角度。", "衝鋒低速時每秒轉向的角度。", "突撃が低速のときの1秒あたりの旋回角度です。", "돌격이 느릴 때 초당 선회 각도입니다.";
    beta_accel: "Acceleration", "加速度", "加速度", "加速度", "가속도";
    beta_accel_help: "Speed gained off the mark, in m/s².", "起步时的加速度（m/s²）。", "起步時的加速度（m/s²）。", "走り出しの加速度（m/s²）です。", "출발할 때의 가속도(m/s²)입니다.";
    beta_accel_top: "Acceleration near top speed", "接近极速时的加速度", "接近極速時的加速度", "最高速付近の加速度", "최고 속도 부근 가속도";
    beta_accel_top_help: "What its acceleration eases to, in m/s².", "加速度最终降到的数值（m/s²）。", "加速度最終降到的數值（m/s²）。", "加速度が落ち着く値（m/s²）です。", "가속도가 줄어 도달하는 값(m/s²)입니다.";
    beta_brake: "Braking", "减速度", "減速度", "減速度", "감속도";
    beta_brake_help: "Speed lost after it overshoots, in m/s².", "冲过目标后的减速度（m/s²）。", "衝過目標後的減速度（m/s²）。", "通り過ぎた後の減速度（m/s²）です。", "지나친 뒤의 감속도(m/s²)입니다.";
    beta_wind_min: "Wind-up, shortest", "蓄力时间（最短）", "蓄力時間（最短）", "予備動作（最短）", "준비 동작(최단)";
    beta_wind_max: "Wind-up, longest", "蓄力时间（最长）", "蓄力時間（最長）", "予備動作（最長）", "준비 동작(최장)";
    beta_wind_help: "Seconds it crouches before a leap, which warns of it.", "扑击前下蹲的秒数，是扑击的预兆。", "撲擊前下蹲的秒數，是撲擊的預兆。", "跳びかかる前にかがむ秒数で、予兆になります。", "도약 전에 웅크리는 시간(초)이며 예고가 됩니다.";
    beta_leap_cd_min: "Leap wait, shortest", "扑击间隔（最短）", "撲擊間隔（最短）", "跳躍の待ち（最短）", "도약 대기(최단)";
    beta_leap_cd_max: "Leap wait, longest", "扑击间隔（最长）", "撲擊間隔（最長）", "跳躍の待ち（最長）", "도약 대기(최장)";
    beta_leap_cd_help: "Seconds it waits after a leap that missed.", "扑击落空后的等待秒数。", "撲擊落空後的等待秒數。", "跳びかかりを外した後の待ち時間（秒）です。", "도약이 빗나간 뒤 기다리는 시간(초)입니다.";
    beta_ram_dmg: "Ram damage", "冲撞伤害", "衝撞傷害", "体当たりダメージ", "충돌 피해";
    beta_ram_dmg_help: "What a TSF's legs take ramming through one.", "战术机撞开它时腿部受到的伤害。", "戰術機撞開它時腿部受到的傷害。", "戦術機が突き抜けるときに脚が受けるダメージです。", "전술기가 들이받고 지나갈 때 다리가 받는 피해입니다.";
    beta_ram_dmg_v: "Ram damage by speed", "随速度增加的冲撞伤害", "隨速度增加的衝撞傷害", "速度による体当たりダメージ", "속도 비례 충돌 피해";
    beta_ram_dmg_v_help: "Added to the ram damage, times the speed.", "乘以速度后加到冲撞伤害上。", "乘以速度後加到衝撞傷害上。", "速度を掛けて体当たりダメージに加えます。", "속도를 곱해 충돌 피해에 더합니다.";
    beta_bite: "Bite", "啃咬", "啃咬", "噛みつき", "물기";
    beta_bite_help: "Damage to a pilot on foot or an allied unit.", "对徒步驾驶员或友军单位的伤害。", "對徒步駕駛員或友軍單位的傷害。", "徒歩の衛士や味方ユニットへのダメージです。", "도보 중인 위사나 아군 유닛에게 주는 피해입니다.";
    beta_slam_torso: "Slam, torso", "重击（躯干）", "重擊（軀幹）", "叩きつけ（胴体）", "내려치기(동체)";
    beta_slam_down_torso: "Slam on a downed machine", "对倒地机体的重击", "對倒地機體的重擊", "倒れた機体への叩きつけ", "쓰러진 기체 내려치기";
    beta_slam_leg: "Slam, each leg", "重击（每条腿）", "重擊（每條腿）", "叩きつけ（脚ごと）", "내려치기(다리마다)";
    beta_slam_pintle: "Slam, each pylon mount", "重击（每个挂架基座）", "重擊（每個掛架基座）", "叩きつけ（パイロン基部ごと）", "내려치기(파일런 마운트마다)";
    beta_swipe_arm: "Swipe, arm", "横扫（手臂）", "橫掃（手臂）", "薙ぎ払い（腕）", "후려치기(팔)";
    beta_swipe_torso: "Swipe, torso", "横扫（躯干）", "橫掃（軀幹）", "薙ぎ払い（胴体）", "후려치기(동체)";
    beta_swipe_head: "Swipe, head", "横扫（头部）", "橫掃（頭部）", "薙ぎ払い（頭部）", "후려치기(머리)";
    beta_swipe_pintle: "Swipe, pylon mount", "横扫（挂架基座）", "橫掃（掛架基座）", "薙ぎ払い（パイロン基部）", "후려치기(파일런 마운트)";
    beta_damage_help: "Damage to a TSF's part: the torso has 150, the head, arms and legs 100, a pylon mount 60.", "对战术机部位的伤害：躯干 150，头、臂、腿各 100，挂架基座 60。", "對戰術機部位的傷害：軀幹 150，頭、臂、腿各 100，掛架基座 60。", "戦術機の部位へのダメージです。胴体は150、頭・腕・脚は100、パイロン基部は60です。", "전술기 부위에 주는 피해입니다. 동체 150, 머리·팔·다리 100, 파일런 마운트 60입니다.";
    beta_pounce_pin: "Pounce pin, torso", "扑倒压制（躯干）", "撲倒壓制（軀幹）", "飛びつき拘束（胴体）", "덮치기 제압(동체)";
    beta_pounce_pin_help: "Damage to the torso when a pounce drags a machine down.", "扑击把机体拖倒时对躯干的伤害。", "撲擊把機體拖倒時對軀幹的傷害。", "飛びついて機体を引き倒すときの胴体へのダメージです。", "덮쳐 기체를 쓰러뜨릴 때 동체에 주는 피해입니다.";
    beta_ally_slam: "Slam on an ally", "对友军的重击", "對友軍的重擊", "味方への叩きつけ", "아군 내려치기";
    beta_ally_swipe: "Swipe on an ally", "对友军的横扫", "對友軍的橫掃", "味方への薙ぎ払い", "아군 후려치기";
    beta_ally_help: "One blow on an allied vehicle or a defence.", "对友军载具或防御设施的单次伤害。", "對友軍載具或防禦設施的單次傷害。", "味方車両や防衛設備への一撃のダメージです。", "아군 차량이나 방어 시설에 가하는 한 번의 피해입니다.";
    beta_trample_v: "Trample speed", "践踏速度", "踐踏速度", "踏みつぶし速度", "짓밟기 속도";
    beta_trample_v_help: "Above this speed it tramples a machine in its path instead of shoving it.", "超过此速度时，它会践踏挡路的机体而不是推开。", "超過此速度時，它會踐踏擋路的機體而不是推開。", "この速度を超えると、進路上の機体を押しのけず踏みつぶします。", "이 속도를 넘으면 앞을 막는 기체를 밀치지 않고 짓밟습니다.";
    beta_cord_slam: "Cord slam", "触手重击", "觸手重擊", "触手の叩きつけ", "촉수 내려치기";
    beta_cord_slam_help: "Damage of the cord's slam on the torso.", "触手重击对躯干的伤害。", "觸手重擊對軀幹的傷害。", "触手の叩きつけが胴体に与えるダメージです。", "촉수 내려치기가 동체에 주는 피해입니다.";
    beta_soak: "Taken off each hit", "每次命中减伤", "每次命中減傷", "命中ごとの軽減", "명중당 감쇄";
    beta_soak_help: "A flat amount off each hit on its health. A 36 mm round does 1.5.", "每次命中生命值时固定减少的伤害。36 mm 弹造成 1.5。", "每次命中生命值時固定減少的傷害。36 mm 彈造成 1.5。", "耐久力への命中ごとに一定量を差し引きます。36 mm弾は1.5です。", "체력에 명중할 때마다 일정량을 뺍니다. 36 mm 탄은 1.5입니다.";
    beta_soak_floor: "Always gets through", "保底穿透比例", "保底穿透比例", "必ず通る割合", "최소 관통 비율";
    beta_soak_floor_help: "The share of a hit that gets through however big the soak.", "无论减伤多大都会生效的伤害比例。", "無論減傷多大都會生效的傷害比例。", "軽減がいくら大きくても通るダメージの割合です。", "감쇄가 아무리 커도 들어가는 피해 비율입니다.";
    beta_slug_cost: "Slug pierce cost", "独头弹穿透损耗", "獨頭彈穿透損耗", "スラグ弾の貫通消費", "슬러그탄 관통 소모";
    beta_slug_cost_help: "The share of the hand gun's 120 mm slug spent going through one.", "手持枪械的 120 mm 独头弹穿过一只时消耗的能量比例。", "手持槍械的 120 mm 獨頭彈穿過一隻時消耗的能量比例。", "手持ち火器の120 mmスラグ弾が1体を貫くときに失う割合です。", "휴대 화기의 120 mm 슬러그탄이 한 개체를 관통할 때 소모하는 비율입니다.";
    beta_ap_cost: "AP pierce cost", "穿甲弹穿透损耗", "穿甲彈穿透損耗", "徹甲弾の貫通消費", "철갑탄 관통 소모";
    beta_ap_cost_help: "The same for the 120 mm and 57 mm AP rounds of the pylon cannons.", "挂架机炮的 120 mm 和 57 mm 穿甲弹的同类数值。", "掛架機砲的 120 mm 和 57 mm 穿甲彈的同類數值。", "パイロン砲の120 mmと57 mm徹甲弾についての同じ値です。", "파일런 기관포의 120 mm 및 57 mm 철갑탄에 대한 같은 값입니다.";
    beta_claw_hp: "Claw health", "钳爪生命值", "鉗爪生命值", "爪の耐久力", "집게 체력";
    beta_claw_hp_help: "Hit points of each claw.", "每只钳爪的耐久值。", "每隻鉗爪的耐久值。", "爪1本ごとの耐久力です。", "집게 하나의 내구도입니다.";
    beta_crest_square: "Square slug on the crest", "正中甲壳冠的独头弹", "正中甲殼冠的獨頭彈", "外殻冠に直角のスラグ弾", "볏에 직각으로 맞은 슬러그탄";
    beta_crest_square_help: "The share of a 120 mm round that strikes the crest square.", "垂直命中甲壳冠的 120 mm 弹的伤害比例。", "垂直命中甲殼冠的 120 mm 彈的傷害比例。", "外殻冠に直角に当たった120 mm弾が通る割合です。", "볏에 직각으로 맞은 120 mm 탄이 통하는 비율입니다.";
    beta_side_back: "Flank and back kill time", "侧背击杀时间", "側背擊殺時間", "側背面の撃破時間", "측후면 처치 시간";
    beta_side_back_help: "The time to kill from the flank and back, against what the zones alone would give.", "从侧面和背面击杀所需时间，相对于仅按部位计算的倍数。", "從側面和背面擊殺所需時間，相對於僅按部位計算的倍數。", "側面や背面から倒すのにかかる時間の、部位の値だけの場合に対する倍率です。", "측면과 후면에서 처치하는 시간이 부위 값만 적용할 때의 몇 배인지입니다.";
    beta_knee_hp: "Knee health", "膝部生命值", "膝部生命值", "膝の耐久力", "무릎 체력";
    beta_knee_hp_help: "Hit points of each knee.", "每个膝部的耐久值。", "每個膝部的耐久值。", "膝1つごとの耐久力です。", "무릎 하나의 내구도입니다.";
    beta_hide_k: "Damage through the hide", "外皮透伤比例", "外皮透傷比例", "表皮を通る割合", "외피 관통 비율";
    beta_hide_k_help: "The share of a hit on its hide that counts.", "命中外皮时生效的伤害比例。", "命中外皮時生效的傷害比例。", "表皮への命中で有効になるダメージの割合です。", "외피에 명중했을 때 적용되는 피해 비율입니다.";
    beta_leg_k: "Leg hit to the knee", "腿部命中传至膝部", "腿部命中傳至膝部", "脚への命中が膝に届く割合", "다리 명중의 무릎 전달";
    beta_leg_k_help: "The share of a hit on a leg that reaches its knee.", "命中腿部的伤害传到膝部的比例。", "命中腿部的傷害傳到膝部的比例。", "脚への命中のうち膝に届く割合です。", "다리에 명중한 피해 중 무릎에 전달되는 비율입니다.";
    beta_eye_k: "Eye hits", "眼部命中倍率", "眼部命中倍率", "目への命中倍率", "눈 명중 배율";
    beta_eye_k_help: "Times a round in its eye.", "命中眼部时的伤害倍数。", "命中眼部時的傷害倍數。", "目に当たった弾の倍率です。", "눈에 맞은 탄의 배율입니다.";
    beta_heavy_dmg: "Counts in full from", "全额生效的伤害", "全額生效的傷害", "全て通るダメージ", "전부 적용되는 피해";
    beta_heavy_dmg_help: "A round this hard or harder is not reduced by the hide.", "达到或超过此伤害的弹药不受外皮减免。", "達到或超過此傷害的彈藥不受外皮減免。", "この威力以上の弾は表皮で軽減されません。", "이 위력 이상의 탄은 외피에 감쇄되지 않습니다.";
    no_form: "The editor has no form for this file yet.", "编辑器暂时没有此文件的编辑表单。", "編輯器暫時沒有此檔案的編輯表單。", "エディターには、このファイルの編集フォームはまだありません。", "편집기에는 아직 이 파일의 편집 양식이 없습니다.";
    add_more: "Add…", "添加…", "新增…", "追加…", "추가…";
    add_guns: "Guns", "枪械", "槍械", "銃", "총기";
    add_shields: "Shields", "盾牌", "盾牌", "シールド", "방패";
    new_mod_more: "New mod…", "新建模组…", "新增模組…", "新規MOD…", "새 모드…";
    new_mod_title: "New mod", "新建模组", "新增模組", "新規MOD", "새 모드";
    mod_name: "Mod name", "模组名称", "模組名稱", "MOD名", "모드 이름";
    empty_patch: "This patch changes nothing yet.", "此补丁尚未做任何更改。", "此修補檔尚未做任何變更。", "このパッチはまだ何も変更しません。", "이 패치는 아직 아무것도 변경하지 않습니다.";
    skipped_patch: "The game skips this patch, as it cannot read it as one.", "游戏无法将此文件作为补丁读取，因此会跳过它。", "遊戲無法將此檔案當作修補檔讀取，因此會略過它。", "ゲームはこのファイルをパッチとして読み取れないため、読み飛ばします。", "게임이 이 파일을 패치로 읽을 수 없어 건너뜁니다.";
    no_items: "No installed mod has a file the editor lists.", "已安装的模组中没有编辑器可列出的文件。", "已安裝的模組中沒有編輯器可列出的檔案。", "インストール済みのMODに、エディターで一覧表示できるファイルはありません。", "설치된 모드에 편집기가 표시할 수 있는 파일이 없습니다.";
    nothing_matches: "Nothing matches the filter.", "没有符合筛选条件的项目。", "沒有符合篩選條件的項目。", "条件に合うものはありません。", "필터와 일치하는 항목이 없습니다.";
    pick_item: "Pick an item on the left.", "在左侧选择一个项目。", "在左側選擇一個項目。", "左の一覧から項目を選んでください。", "왼쪽에서 항목을 선택하세요.";
    overwritten: "The mod was rebuilt or updated after your last save, so your changes are gone. Saving again keeps the new file as the original.", "上次保存后该模组被重新构建或更新，你的修改已丢失。再次保存时会把新文件当作原始文件。", "上次儲存後該模組被重新建置或更新，你的修改已遺失。再次儲存時會把新檔案當作原始檔案。", "前回の保存後にMODが再ビルドまたは更新されたため、変更は失われました。もう一度保存すると、新しいファイルが元のファイルになります。", "마지막 저장 후 모드가 다시 빌드되거나 업데이트되어 변경 사항이 사라졌습니다. 다시 저장하면 새 파일을 원본으로 유지합니다.";
    multiplayer: "In multiplayer everyone needs the same files, so share your edited mod with the people you play with.", "多人游戏要求所有人的文件一致，请把修改后的模组分享给一起玩的人。", "多人遊戲要求所有人的檔案一致，請把修改後的模組分享給一起玩的人。", "マルチプレイでは全員が同じファイルを必要とします。編集したMODは一緒に遊ぶ人と共有してください。", "멀티플레이에서는 모두 같은 파일이 필요하므로 편집한 모드를 함께 플레이하는 사람들과 공유하세요.";
    servo_strain: "Servo strain", "伺服负荷", "伺服負荷", "サーボ負荷", "서보 부하";
    badge_strain: "STRAIN", "负荷", "負荷", "負荷", "부하";
    strain_bar_card: "BAR", "负荷槽", "負荷槽", "ゲージ", "게이지";
    strain_moves_card: "MOVES", "招式", "招式", "技", "기술";
    strain_move: "Move", "招式", "招式", "技", "기술";
    strain_cost: "Cost", "消耗", "消耗", "コスト", "소모량";
    strain_joints: "Joints", "关节", "關節", "関節", "관절";
    strain_rest: "Wait before draining", "下降前等待", "下降前等待", "回復までの待ち時間", "감소 전 대기";
    strain_rest_help: "Seconds after a special move before the bar drains.", "特殊招式后，负荷槽开始下降前的秒数。", "特殊招式後，負荷槽開始下降前的秒數。", "特殊技の後、ゲージが下がり始めるまでの秒数。", "특수 기술 후 게이지가 줄기 시작할 때까지의 초.";
    strain_drain: "Drain a second", "每秒下降", "每秒下降", "毎秒の回復量", "초당 감소량";
    strain_drain_help: "How much of the bar drains each second.", "负荷槽每秒下降的比例。", "負荷槽每秒下降的比例。", "ゲージが1秒ごとに下がる割合。", "게이지가 초마다 줄어드는 비율.";
    strain_unlock: "Unlocks at", "解锁阈值", "解鎖門檻", "ロック解除値", "잠금 해제 기준";
    strain_unlock_help: "After the bar is full, special moves come back once it drains to this.", "负荷槽满后，降到此值时特殊招式恢复可用。", "負荷槽滿後，降到此值時特殊招式恢復可用。", "ゲージが満杯になった後、この値まで下がると特殊技が使えるようになります。", "게이지가 가득 찬 뒤 이 값까지 줄면 특수 기술을 다시 쓸 수 있습니다.";
    strain_chip_hp: "Joint damage", "关节损伤", "關節損傷", "関節ダメージ", "관절 피해";
    strain_chip_hp_help: "HP lost by each joint that the move filling the bar used.", "使负荷槽满的招式所用的每个关节损失的 HP。", "使負荷槽滿的招式所用的每個關節損失的 HP。", "ゲージを満杯にした技が使った各関節の失う HP。", "게이지를 가득 채운 기술이 사용한 각 관절이 잃는 HP.";
    strain_chip_floor: "Joint floor", "关节下限", "關節下限", "関節の下限", "관절 하한";
    strain_chip_floor_help: "The share of a joint's full HP that this damage never takes it below.", "此损伤不会让关节 HP 低于其上限的这一比例。", "此損傷不會讓關節 HP 低於其上限的這一比例。", "このダメージで関節の HP が最大値のこの割合を下回ることはありません。", "이 피해로 관절 HP가 최대치의 이 비율 아래로 내려가지 않습니다.";
    move_lunge: "Lunge", "突刺", "突刺", "突進斬り", "돌진 베기";
    move_lunge_input: "double tap + sword", "双击方向 + 剑", "雙擊方向 + 劍", "方向2度押し + 剣", "방향 두 번 + 검";
    move_noe_pivot_cut: "NOE pivot cut", "NOE 回身斩", "NOE 迴身斬", "NOE ピボット斬り", "NOE 피벗 베기";
    move_noe_pivot_cut_input: "NOE Q+D / A+E + sword", "NOE 中 Q+D / A+E + 剑", "NOE 中 Q+D / A+E + 劍", "NOE 中に Q+D / A+E + 剣", "NOE 중 Q+D / A+E + 검";
    move_slash_360: "360 slash", "360 度斩", "360 度斬", "360度斬り", "360도 베기";
    move_slash_360_input: "Q+E on the feet", "地面上 Q+E", "地面上 Q+E", "地上で Q+E", "지상에서 Q+E";
    move_vault_ground: "Ground vault", "地面翻越斩", "地面翻越斬", "地上ヴォルト", "지상 도약 베기";
    move_vault_ground_input: "Q+D / A+E on the ground", "地面上 Q+D / A+E", "地面上 Q+D / A+E", "地上で Q+D / A+E", "지상에서 Q+D / A+E";
    move_vault: "Vault", "翻越斩", "翻越斬", "ヴォルト", "도약 베기";
    move_vault_input: "Q+D / A+E off NOE", "非 NOE 时 Q+D / A+E", "非 NOE 時 Q+D / A+E", "NOE 以外で Q+D / A+E", "NOE가 아닐 때 Q+D / A+E";
    move_vault_air_input: "Q+D / A+E off the feet", "空中 Q+D / A+E", "空中 Q+D / A+E", "空中で Q+D / A+E", "공중에서 Q+D / A+E";
    move_flurry: "Flurry", "乱舞", "亂舞", "乱舞", "난무";
    move_flurry_input: "Q Q / E E + sword", "Q Q / E E + 剑", "Q Q / E E + 劍", "Q Q / E E + 剣", "Q Q / E E + 검";
    move_spin: "Spin", "回旋斩", "迴旋斬", "回転斬り", "회전 베기";
    move_spin_input: "Q+E off the feet or in NOE", "空中或 NOE 中 Q+E", "空中或 NOE 中 Q+E", "空中か NOE 中に Q+E", "공중 또는 NOE 중 Q+E";
    move_spin_air_input: "Q+E off the feet", "空中 Q+E", "空中 Q+E", "空中で Q+E", "공중에서 Q+E";
    move_plunge: "Plunge", "下刺", "下刺", "急降下突き", "급강하 찌르기";
    move_plunge_input: "Alt+C from jump", "跳跃中 Alt+C", "跳躍中 Alt+C", "ジャンプ中に Alt+C", "점프 중 Alt+C";
    move_noe_spin: "NOE spin", "NOE 回旋斩", "NOE 迴旋斬", "NOE 回転斬り", "NOE 회전 베기";
    move_noe_spin_input: "Q+E in NOE", "NOE 中 Q+E", "NOE 中 Q+E", "NOE 中に Q+E", "NOE 중 Q+E";
    move_drill: "Drill", "钻斩", "鑽斬", "ドリル", "드릴";
    move_drill_input: "--old-spin only", "仅限 --old-spin", "僅限 --old-spin", "--old-spin のみ", "--old-spin 전용";
    joints_arms: "Arms", "手臂", "手臂", "腕", "팔";
    joints_legs: "Legs", "腿部", "腿部", "脚", "다리";
    joints_both: "Both", "两者", "兩者", "両方", "둘 다";
    joints_none: "None", "无", "無", "なし", "없음";
    strain_footer: "Only what you change is saved. Only your own machine uses these values.", "只保存你修改的内容。这些数值只用于你自己的机体。", "只儲存你修改的內容。這些數值只用於你自己的機體。", "変更した内容だけが保存されます。この値は自分の機体にだけ使われます。", "변경한 값만 저장됩니다. 이 값은 자신의 기체에만 적용됩니다.";
    shield_card: "SHIELD", "盾牌", "盾牌", "シールド", "방패";
    firepower: "FIREPOWER", "火力", "火力", "火力", "화력";
    ammo: "AMMO", "弹药", "彈藥", "弾薬", "탄약";
    handling: "HANDLING", "操控", "操控", "操作性", "조작성";
    fire_control_card: "FIRE CONTROL", "射击控制", "射擊控制", "射撃管制", "사격 제어";
    calibre: "Calibre", "口径", "口徑", "口径表示", "구경";
    calibre_help: "What the LORE HUD shows for this gun: 57 shows 57mm, or type up to 8 characters such as .50 CAL. Game version 0.7.8 or newer; without it the HUD shows 36mm.", "LORE 平视显示器上显示的口径：输入 57 显示 57mm，或输入最多 8 个字符，如 .50 CAL。需要游戏版本 0.7.8 或更新；留空则显示 36mm。", "LORE 抬頭顯示器上顯示的口徑：輸入 57 顯示 57mm，或輸入最多 8 個字元，如 .50 CAL。需要遊戲版本 0.7.8 或更新；留空則顯示 36mm。", "LORE HUD に表示される口径。57 なら 57mm、または .50 CAL のように最大8文字。ゲームバージョン 0.7.8 以降が必要。空欄なら 36mm と表示されます。", "LORE HUD에 표시되는 구경입니다. 57을 입력하면 57mm로 표시되며, .50 CAL처럼 최대 8자의 문자를 입력할 수 있습니다. 게임 버전 0.7.8 이상이 필요하며, 없으면 HUD에 36mm로 표시됩니다.";
    positioning_card: "POSITIONING", "持握位置", "持握位置", "構え位置", "파지 위치";
    positioning_note: "Where the hands and the butt go on a two-handed gun, in the model's units. Leave a point at default and the game holds the gun the way the Type 87 Support is held. Needs game version 0.7.8 for two_palm and the butt to take effect.", "双手枪械上双手与枪托的位置，单位与模型一致。保持默认时，游戏按 87 式支援炮的持握方式持枪。two_palm 和枪托需要游戏版本 0.7.8。", "雙手槍械上雙手與槍托的位置，單位與模型一致。保持預設時，遊戲依 87 式支援炮的持握方式持槍。two_palm 和槍托需要遊戲版本 0.7.8。", "両手持ちの銃で、手と銃床が来る位置（モデルの単位）。既定のままなら、87式支援砲と同じ持ち方になります。two_palm と銃床にはゲームバージョン 0.7.8 が必要です。", "양손 총기에서 손과 개머리판이 놓이는 위치(모델 단위)입니다. 기본값으로 두면 게임은 87식 지원포처럼 총을 듭니다. two_palm과 개머리판이 적용되려면 게임 버전 0.7.8이 필요합니다.";
    point_two_palm: "Left palm", "左掌", "左掌", "左手のひら", "왼손바닥";
    point_two_palm_help: "two_palm: where the left palm meets the gun's underside. Used before the support point.", "two_palm：左掌接触枪身下侧的位置，优先于支撑点使用。", "two_palm：左掌接觸槍身下側的位置，優先於支撐點使用。", "two_palm：左手のひらが銃の下面に触れる位置。支持点より先に使われます。", "two_palm: 왼손바닥이 총기 아래쪽에 닿는 위치입니다. 지지점보다 먼저 사용됩니다.";
    point_two_support: "Left hand", "左手", "左手", "左手", "왼손";
    point_two_support_help: "two_support: the left hand's place under the gun.", "two_support：左手在枪身下方的位置。", "two_support：左手在槍身下方的位置。", "two_support：銃の下での左手の位置。", "two_support: 총기 아래에서 왼손이 놓이는 위치입니다.";
    point_two_butt: "Butt", "枪托", "槍托", "銃床", "개머리판";
    point_two_butt_help: "two_butt: the middle of the butt. It moves the whole hold: a higher butt holds the gun lower, a butt further back holds it further forward.", "two_butt：枪托中心。它会移动整个持握：枪托越高，枪越低；枪托越靠后，枪越靠前。", "two_butt：槍托中心。它會移動整個持握：槍托越高，槍越低；槍托越靠後，槍越靠前。", "two_butt：銃床の中心。持ち方全体が動きます。高くすると銃は低く、後ろにすると前に出ます。", "two_butt: 개머리판의 중앙입니다. 파지 전체가 움직입니다. 개머리판이 높을수록 총이 낮아지고, 뒤로 갈수록 총이 앞으로 나옵니다.";
    sounds_card: "SOUNDS", "音效", "音效", "サウンド", "사운드";
    save_item_hover: "Write the changes into the mod", "将修改写入模组", "將修改寫入模組", "変更をMODに書き込みます", "변경 사항을 모드에 씁니다";
    discard: "Discard changes", "放弃修改", "捨棄修改", "変更を破棄", "변경 사항 버리기";
    restore: "Restore original", "恢复原始文件", "復原原始檔案", "オリジナルに戻す", "원본 복원";
    restore_hover: "Put the file back as it was before your first save, or at your new default", "将文件恢复到首次保存之前的状态，或你设定的新默认值", "將檔案復原到首次儲存之前的狀態，或你設定的新預設值", "最初に保存する前の状態、または新しいデフォルトにファイルを戻します", "처음 저장하기 전 상태 또는 새 기본값으로 파일을 되돌립니다";
    overwrite_defaults: "Overwrite defaults", "覆盖默认值", "覆蓋預設值", "デフォルトを上書き", "기본값 덮어쓰기";
    overwrite_hover: "Save your modified values as the new default for Restore original", "将修改后的数值保存为新的默认值，供“恢复原始文件”使用", "將修改後的數值儲存為新的預設值，供「復原原始檔案」使用", "変更した値を「オリジナルに戻す」で使う新しいデフォルトとして保存します", "수정한 값을 '원본 복원'의 새 기본값으로 저장합니다";
    overwrite_warning: "This saves your modified values as the new default. From now on, Restore original brings back these values instead of the ones from before your edits. Settings marked “default” still use the game's own values.", "这会将你修改后的数值保存为新的默认值。今后“恢复原始文件”会恢复到这些数值，而不是修改前的数值。标记为“默认”的设置仍使用游戏自带的数值。", "這會將你修改後的數值儲存為新的預設值。今後「復原原始檔案」會復原到這些數值，而不是修改前的數值。標記為「預設」的設定仍使用遊戲內建的數值。", "変更した値を新しいデフォルトとして保存します。今後「オリジナルに戻す」では、編集前の値ではなくこの値に戻ります。「デフォルト」と表示される設定は、引き続きゲーム本来の値を使います。", "수정한 값을 새 기본값으로 저장합니다. 이제부터 '원본 복원'은 수정 전 값이 아닌 이 값으로 되돌립니다. '기본'으로 표시된 설정은 계속 게임 자체 값을 사용합니다.";
    restore_warning: "Your changes to this item are discarded, saved or not, and so are the sounds you added to it.", "你对此项目所做的修改（无论是否已保存）以及为它添加的音效都将被丢弃。", "你對此項目所做的修改（無論是否已儲存）以及為它加入的音效都將被捨棄。", "このアイテムへの変更は、保存済みかどうかに関係なく破棄され、追加したサウンドも削除されます。", "이 항목에 대한 변경 사항(저장 여부와 관계없이)과 추가한 사운드가 모두 버려집니다.";
    cannot_be_undone: "This can't be undone.", "此操作无法撤销。", "此操作無法復原。", "この操作は元に戻せません。", "이 작업은 되돌릴 수 없습니다.";
    edited_by_you: "edited by you", "已由你修改", "已由你修改", "編集済み", "직접 편집함";
    name_hint: "Name shown in the hangar", "机库中显示的名称", "機庫中顯示的名稱", "格納庫に表示される名前", "격납고에 표시되는 이름";
    about_hint: "One line for the hangar", "机库中显示的一行说明", "機庫中顯示的一行說明", "格納庫に表示される一行の説明", "격납고에 표시되는 한 줄 설명";
    author: "Author", "作者", "作者", "作者", "제작자";
    author_hint: "Who made the mod", "模组作者", "模組作者", "このMODの作者", "모드를 만든 사람";
    author_hover: "For the whole mod. Saved into its mod.json.", "适用于整个模组，保存在其 mod.json 中。", "適用於整個模組，儲存在其 mod.json 中。", "MOD全体の設定です。mod.json に保存されます。", "모드 전체에 적용됩니다. mod.json에 저장됩니다.";
    needs: "Needs", "依赖", "相依模組", "必要なMOD", "필요한 모드";
    needs_hover: "The mods this one needs, for the whole mod. Saved into its mod.json.", "本模组需要的模组，适用于整个模组，保存在其 mod.json 中。", "本模組需要的模組，適用於整個模組，儲存在其 mod.json 中。", "このMODに必要なMODです。MOD全体の設定で、mod.json に保存されます。", "이 모드에 필요한 모드입니다. 모드 전체에 적용되며 mod.json에 저장됩니다.";
    not_installed: "not installed", "未安装", "未安裝", "未インストール", "설치되지 않음";
    no_other_mods: "No other mods to add.", "没有可添加的其他模组。", "沒有可加入的其他模組。", "追加できるMODはありません。", "추가할 다른 모드가 없습니다.";
    needs_loop: "Two mods that need each other, directly or through others, never load.", "直接或间接互相依赖的两个模组都无法加载。", "直接或間接互相相依的兩個模組都無法載入。", "直接または他のMODを介して互いを必要とするMODは、どちらも読み込まれません。", "직접 또는 다른 모드를 거쳐 서로를 필요로 하는 두 모드는 모두 불러오지 못합니다.";
    rounds_a_minute: "ROUNDS A MINUTE", "每分钟射速", "每分鐘射速", "毎分発射数", "분당 발사 수";
    damage_per_shot: "DAMAGE PER SHOT", "单发伤害", "單發傷害", "1発のダメージ", "발당 피해량";
    damage_per_second: "DAMAGE PER SECOND", "每秒伤害", "每秒傷害", "毎秒ダメージ", "초당 피해량";
    balance_score: "BALANCE SCORE", "平衡评分", "平衡評分", "バランス評価", "밸런스 점수";
    band_weak: "Weak", "偏弱", "偏弱", "弱い", "약함";
    band_stock: "Stock-like", "接近原版", "接近原版", "標準並み", "기본에 가까움";
    band_strong: "Strong", "偏强", "偏強", "強い", "강함";
    band_very_strong: "Very strong", "很强", "很強", "とても強い", "매우 강함";
    band_overpowered: "Overpowered", "过强", "過強", "強すぎる", "지나치게 강함";
    score_help: "0 to 10. The game's own gun or shield of the same kind is 5. This is the manager's estimate, not a game number.", "0 到 10 分。游戏自带的同类枪或盾为 5 分。这是管理器的估算，并非游戏数值。", "0 到 10 分。遊戲內建的同類槍或盾為 5 分。這是管理器的估算，並非遊戲數值。", "0〜10。ゲーム標準の同じ種類の銃や盾が5です。マネージャーによる目安で、ゲームの数値ではありません。", "0에서 10까지. 같은 종류의 게임 기본 총기나 방패는 5입니다. 이는 매니저의 추정치이며 게임 수치가 아닙니다.";
    lock_card: "LOCK-ON", "锁定", "鎖定", "ロックオン", "록온";
    lock_time: "Lock time", "锁定时间", "鎖定時間", "ロック時間", "록온 시간";
    lock_time_help: "Seconds for each lock.", "每次锁定所需的秒数。", "每次鎖定所需的秒數。", "1ロックにかかる秒数です。", "록온 한 번에 걸리는 시간(초)입니다.";
    lock_range: "Lock range", "锁定距离", "鎖定距離", "ロック距離", "록온 거리";
    lock_range_help: "How far the seeker looks for targets and holds its locks, in metres.", "搜索目标和保持锁定的距离（米）。", "搜尋目標與保持鎖定的距離（公尺）。", "目標を探してロックを保つ距離（メートル）です。", "목표를 찾고 록온을 유지하는 거리(미터)입니다.";
    lock_cone: "Lock cone", "锁定角度", "鎖定角度", "ロック角度", "록온 각도";
    lock_cone_help: "Degrees off the reticle the seeker looks. The HUD's dashed circle is this wide.", "导引头从准星向外搜索的角度。HUD 虚线圆的大小与之一致。", "尋標器從準星向外搜尋的角度。HUD 虛線圓的大小與之一致。", "照準からシーカーが探す角度です。HUD の破線の円はこの広さになります。", "조준점에서 시커가 탐색하는 각도입니다. HUD의 점선 원이 이 크기입니다.";
    max_locks: "Most locks", "最多锁定数", "最多鎖定數", "最大ロック数", "최대 록온 수";
    max_locks_help: "The most locks at once.", "同时锁定的最大数量。", "同時鎖定的最大數量。", "同時にロックできる最大数です。", "동시에 록온할 수 있는 최대 수입니다.";
    max_locks_gun: "0 means the rounds loaded.", "0 表示按装填的弹数。", "0 表示按裝填的彈數。", "0 は装填している弾数です。", "0은 장전된 탄 수를 뜻합니다.";
    max_locks_rack: "0 means the salvo.", "0 表示按齐射数。", "0 表示按齊射數。", "0 は一斉射の数です。", "0은 일제 사격 수를 뜻합니다.";
    locks_per_target: "Per target", "单目标锁定", "單目標鎖定", "目標ごと", "목표당";
    locks_per_target_help: "The most locks on one target, when there are fewer targets than locks.", "目标少于锁定数时，单个目标的最大锁定数。", "目標少於鎖定數時，單一目標的最大鎖定數。", "目標がロック数より少ないとき、1つの目標に重ねる最大数です。", "목표가 록온 수보다 적을 때 한 목표에 겹치는 최대 수입니다.";
    lock_drop: "Drop time", "脱锁时间", "脫鎖時間", "ロック解除時間", "록온 해제 시간";
    lock_drop_help: "Seconds a locked target may stay out of the circle or the range before its lock drops.", "已锁定目标离开圆圈或超出距离后，经过多少秒解除锁定。", "已鎖定目標離開圓圈或超出距離後，經過多少秒解除鎖定。", "ロックした目標が円や距離の外に出てから、ロックが外れるまでの秒数です。", "록온한 목표가 원이나 거리를 벗어난 뒤 록온이 풀리기까지의 시간(초)입니다.";
    lock_tones: "Tones", "提示音", "提示音", "ロック音", "록온 신호음";
    lock_tones_help: "A short tone each lock and a steady tone at full lock.", "每次锁定发出短音，全部锁定后发出长音。", "每次鎖定發出短音，全部鎖定後發出長音。", "ロックするたびに短い音、すべてロックすると連続音が鳴ります。", "록온할 때마다 짧은 음, 모두 록온하면 연속음이 납니다.";
    target_order: "Target order", "目标顺序", "目標順序", "目標の順序", "목표 순서";
    target_order_help: "Which classes lock first. The nearest goes first within a class.", "优先锁定的种类。同一种类中先锁定最近的。", "優先鎖定的種類。同一種類中先鎖定最近的。", "先にロックする種類の順です。同じ種類では近いものが先です。", "먼저 록온할 종류의 순서입니다. 같은 종류에서는 가까운 것이 먼저입니다.";
    class_tsf: "Rival TSF", "敌方战术机", "敵方戰術機", "対戦相手の戦術機", "상대 전술기";
    class_destroyer: "Destroyer-class", "突击级", "突擊級", "突撃級", "돌격급";
    class_grappler: "Grappler-class", "要击级", "要擊級", "要撃級", "요격급";
    class_laser: "Laser-class", "光线级", "光線級", "光線級", "광선급";
    class_tank: "Tank-class", "战车级", "戰車級", "戦車級", "전차급";
    class_soldier: "Soldier-class", "士兵级", "士兵級", "兵士級", "병사급";
    move_up: "Move up", "上移", "上移", "上へ移動", "위로 이동";
    move_down: "Move down", "下移", "下移", "下へ移動", "아래로 이동";
    projectile_card: "PROJECTILE", "弹体", "彈體", "弾体", "발사체";
    projectile_kind: "Kind", "类型", "類型", "種類", "종류";
    projectile_kind_help: "What the gun fires.", "这把枪发射什么。", "這把槍發射什麼。", "この銃が撃つものです。", "이 총이 발사하는 것입니다.";
    kind_round: "Round", "实弹", "實彈", "実弾", "탄환";
    kind_explosive: "Explosive", "爆炸弹", "爆炸彈", "炸裂弾", "폭발탄";
    kind_beam: "Beam", "光束", "光束", "ビーム", "빔";
    kind_missile: "Missile", "导弹", "飛彈", "ミサイル", "미사일";
    ai_wing_note: "AI wingmen always fire the game's plain round.", "AI 僚机始终发射游戏的普通子弹。", "AI 僚機一律發射遊戲的普通子彈。", "AI僚機は常にゲームの通常弾を撃ちます。", "AI 윙맨은 항상 게임의 일반 탄환을 발사합니다.";
    shot_speed: "Speed", "速度", "速度", "速度", "속도";
    shot_speed_help: "Metres a second; for a missile, its top speed. Left alone, a round or shell takes the gun's round speed.", "米/秒；导弹为最高速度。不设置时，子弹和炮弹使用枪的弹速。", "公尺/秒；飛彈為最高速度。不設定時，子彈和砲彈使用槍的彈速。", "メートル毎秒。ミサイルは最高速度です。未設定の弾と榴弾は銃の弾速を使います。", "초당 미터. 미사일은 최고 속도입니다. 설정하지 않으면 탄환과 포탄은 총의 탄속을 사용합니다.";
    shot_gravity: "Gravity", "重力", "重力", "重力", "중력";
    shot_gravity_help: "How much it falls, against the game's rounds. 0 flies straight.", "相对游戏子弹的下坠量。0 为直线飞行。", "相對遊戲子彈的下墜量。0 為直線飛行。", "ゲームの弾に対する落下の倍率です。0なら直進します。", "게임 탄환 대비 낙하량입니다. 0이면 직진합니다.";
    shot_pierce: "Pierce", "贯穿", "貫穿", "貫通", "관통";
    shot_pierce_help: "How many BETA it goes on through.", "可继续贯穿的 BETA 数量。", "可繼續貫穿的 BETA 數量。", "貫通して進むBETAの数です。", "관통하고 지나가는 BETA의 수입니다.";
    burst_radius: "Burst radius", "爆炸半径", "爆炸半徑", "爆発半径", "폭발 반경";
    burst_radius_help: "Metres.", "单位为米。", "單位為公尺。", "単位はメートルです。", "단위는 미터입니다.";
    burst_damage: "Burst damage", "爆炸伤害", "爆炸傷害", "爆発ダメージ", "폭발 피해량";
    burst_damage_help: "Damage at the middle of the burst. A direct hit also does the gun's damage.", "爆炸中心的伤害。直接命中时还会造成枪的伤害。", "爆炸中心的傷害。直接命中時還會造成槍的傷害。", "爆発の中心でのダメージです。直撃すると銃のダメージも加わります。", "폭발 중심의 피해량입니다. 직격하면 총의 피해량도 더해집니다.";
    burst_falloff: "Falloff", "伤害衰减", "傷害衰減", "威力減衰", "피해 감쇠";
    burst_falloff_help: "The share of the burst damage lost by its edge.", "爆炸边缘损失的伤害比例。", "爆炸邊緣損失的傷害比例。", "爆発の端で失われるダメージの割合です。", "폭발 가장자리에서 줄어드는 피해 비율입니다.";
    beam_range: "Range", "射程", "射程", "射程", "사거리";
    beam_range_help: "Metres the beam reaches.", "光束到达的距离（米）。", "光束到達的距離（公尺）。", "ビームが届く距離（メートル）です。", "빔이 닿는 거리(미터)입니다.";
    beam_width: "Beam width", "光束宽度", "光束寬度", "ビームの幅", "빔 너비";
    beam_width_help: "Metres.", "单位为米。", "單位為公尺。", "単位はメートルです。", "단위는 미터입니다.";
    missile_accel: "Acceleration", "加速度", "加速度", "加速度", "가속도";
    hangar_card: "HANGAR", "机库", "機庫", "格納庫", "격납고";
    hangar_tab: "Hangar tab", "机库分类", "機庫分類", "格納庫のタブ", "격납고 탭";
    hangar_tab_help: "The tab it goes under in the hangar's equipment picker.", "它在机库装备选择窗口中所在的分类页。", "它在機庫裝備選擇視窗中所在的分類頁。", "格納庫の装備選択でこれが入るタブです。", "격납고 장비 선택 창에서 들어가는 탭입니다.";
    tab_one_handed: "One-handed", "单手", "單手", "片手持ち", "한 손";
    tab_two_handed: "Two-handed", "双手", "雙手", "両手持ち", "양손";
    tab_blade: "Blade", "刀剑", "刀劍", "ブレード", "도검";
    tab_shield: "Shield", "盾牌", "盾牌", "シールド", "방패";
    tab_other: "Other", "其他", "其他", "その他", "기타";
    hangar_drag: "Drag", "阻力", "阻力", "空気抵抗", "공기 저항";
    hangar_drag_help: "What carrying it adds to the machine's air drag: 0.04 is 4 % more.", "携带它给机体增加的空气阻力：0.04 表示增加 4%。", "攜帶它給機體增加的空氣阻力：0.04 表示增加 4%。", "装備すると機体の空気抵抗が増える量です。0.04 で 4% 増えます。", "장비하면 기체의 공기 저항이 늘어나는 양입니다. 0.04는 4% 증가입니다.";
    unlocked_by: "Unlocked by", "解锁条件", "解鎖條件", "解禁条件", "해금 조건";
    unlocked_by_help: "Research that must be done before the hangar offers it.", "完成这项研发后，机库才会提供它。", "完成這項研發後，機庫才會提供它。", "この研究が終わるまで格納庫には出ません。", "이 연구를 마쳐야 격납고에 나옵니다.";
    unlock_nothing: "Nothing", "无", "無", "なし", "없음";
    hangar_issued: "In the hangar", "机库中提供", "機庫中提供", "格納庫に表示", "격납고에 표시";
    hangar_issued_help: "Unticked, the hangar doesn't offer it.", "取消勾选后，机库不再提供它。", "取消勾選後，機庫不再提供它。", "チェックを外すと格納庫に出ません。", "체크를 해제하면 격납고에 나오지 않습니다.";
    rack_card: "RACK", "挂架", "掛架", "ラック", "랙";
    rack_missiles: "Missiles", "导弹数", "飛彈數", "ミサイル数", "미사일 수";
    rack_missiles_help: "How many each rack holds.", "每个挂架装载的数量。", "每個掛架裝載的數量。", "ラック1基の搭載数です。", "랙 하나에 싣는 수입니다.";
    rack_salvo: "Salvo size", "齐射数", "齊射數", "一斉射の数", "일제 사격 수";
    rack_salvo_help: "Missiles one press fires.", "按一次发射的导弹数。", "按一次發射的飛彈數。", "1回の操作で撃つミサイルの数です。", "한 번 눌러 발사하는 미사일 수입니다.";
    rack_salvo_gap: "Salvo gap", "齐射间隔", "齊射間隔", "発射間隔", "발사 간격";
    rack_salvo_gap_help: "Seconds between the missiles of a salvo.", "同一次齐射中两枚导弹的间隔（秒）。", "同一次齊射中兩枚飛彈的間隔（秒）。", "一斉射のミサイルの間隔（秒）です。", "일제 사격에서 미사일 사이의 간격(초)입니다.";
    launch_point: "Launch point", "发射点", "發射點", "発射位置", "발사 위치";
    launch_point_help: "Where the missiles leave from, in metres in the model's frame. A model with its own missiles launches from those.", "导弹飞出的位置，以模型坐标计（米）。模型自带导弹时从各导弹处发射。", "飛彈飛出的位置，以模型座標計（公尺）。模型自帶飛彈時從各飛彈處發射。", "ミサイルが出る位置です。モデル座標のメートル単位です。ミサイルを持つモデルは各ミサイルの位置から撃ちます。", "미사일이 나가는 위치로, 모델 좌표의 미터 단위입니다. 미사일이 있는 모델은 각 미사일 위치에서 발사합니다.";
    no_rack_mounts: "No ticked mod gives a machine rack mounts, so the hangar won't offer this rack.", "已勾选的模组都没有给任何机体提供挂架安装点，机库不会提供此挂架。", "已勾選的模組都沒有給任何機體提供掛架安裝點，機庫不會提供此掛架。", "チェックしたMODには機体にラックのマウントを与えるものがないため、格納庫にこのラックは出ません。", "선택한 모드 중 기체에 랙 마운트를 주는 것이 없어 격납고에 이 랙이 나오지 않습니다.";
    rack_kind_help: "What the rack fires.", "挂架发射什么。", "掛架發射什麼。", "ラックが撃つものです。", "랙이 발사하는 것입니다.";
    rack_speed_help: "Metres a second; for a missile, its top speed. Left alone, 250.", "米/秒；导弹为最高速度。不设置时为 250。", "公尺/秒；飛彈為最高速度。不設定時為 250。", "メートル毎秒。ミサイルは最高速度です。未設定なら 250 です。", "초당 미터. 미사일은 최고 속도입니다. 설정하지 않으면 250입니다.";
    rack_burst_damage_help: "Damage at the middle of the burst. A rack's shot does no other damage.", "爆炸中心的伤害。挂架的弹体没有其他伤害。", "爆炸中心的傷害。掛架的彈體沒有其他傷害。", "爆発の中心でのダメージです。ラックの弾にはほかのダメージはありません。", "폭발 중심의 피해량입니다. 랙의 발사체는 다른 피해를 주지 않습니다.";
    missile_accel_help: "Metres a second, each second, up to its top speed.", "每秒增加的速度（米/秒），直到最高速度。", "每秒增加的速度（公尺/秒），直到最高速度。", "最高速度まで1秒ごとに増える速度（m/s）です。", "최고 속도까지 매초 늘어나는 속도(m/s)입니다.";
    missile_launch_speed: "Launch speed", "发射初速", "發射初速", "発射初速", "발사 초속";
    missile_launch_speed_help: "Metres a second as it leaves the rail.", "离轨时的速度（米/秒）。", "離軌時的速度（公尺/秒）。", "発射した瞬間の速度（m/s）です。", "발사되는 순간의 속도(m/s)입니다.";
    missile_turn: "Turn rate", "转向速率", "轉向速率", "旋回速度", "선회율";
    missile_turn_help: "Degrees a second it can turn.", "每秒可转向的角度。", "每秒可轉向的角度。", "1秒間に曲がれる角度（度）です。", "초당 선회할 수 있는 각도입니다.";
    missile_fuel: "Fuel", "燃料", "燃料", "燃料", "연료";
    missile_fuel_help: "Seconds the motor burns.", "发动机工作的秒数。", "發動機運作的秒數。", "モーターが燃焼する秒数です。", "모터가 연소하는 시간(초)입니다.";
    missile_arm: "Arming distance", "解除保险距离", "解除保險距離", "信管作動距離", "신관 작동 거리";
    missile_arm_help: "Metres flown before it can burst.", "飞过这段距离（米）后才会爆炸。", "飛過這段距離（公尺）後才會爆炸。", "この距離（メートル）を飛ぶまで爆発しません。", "이 거리(미터)를 날아간 뒤에야 폭발합니다.";
    missile_smoke: "Smoke trail", "尾烟", "尾煙", "噴煙", "연기 꼬리";
    missile_smoke_help: "A trail of smoke behind the missile.", "导弹后方的烟迹。", "飛彈後方的煙跡。", "ミサイルの後ろに残る煙です。", "미사일 뒤에 남는 연기입니다.";
    tracer_color: "Tracer colour", "曳光颜色", "曳光顏色", "曳光の色", "예광 색상";
    tracer_color_help: "The colour of the streak or beam. Left alone, the game's own.", "曳光或光束的颜色。不设置时使用游戏默认颜色。", "曳光或光束的顏色。不設定時使用遊戲預設顏色。", "曳光やビームの色です。未設定ならゲームの色になります。", "예광이나 빔의 색상입니다. 설정하지 않으면 게임 색상을 사용합니다.";
    tracer_width: "Tracer width", "曳光宽度", "曳光寬度", "曳光の幅", "예광 너비";
    tracer_width_help: "Times the game's streak width.", "游戏曳光宽度的倍数。", "遊戲曳光寬度的倍數。", "ゲームの曳光の幅に対する倍率です。", "게임 예광 너비의 배수입니다.";
    tracer_length: "Tracer length", "曳光长度", "曳光長度", "曳光の長さ", "예광 길이";
    tracer_length_help: "Times the game's streak length.", "游戏曳光长度的倍数。", "遊戲曳光長度的倍數。", "ゲームの曳光の長さに対する倍率です。", "게임 예광 길이의 배수입니다.";
    reset: "Reset", "重置", "重設", "リセット", "초기화";
    reset_hover: "Leave this to the game", "交给游戏决定", "交給遊戲決定", "ゲームの既定値に任せます", "게임에 맡깁니다";
    default_value: "default", "默认", "預設", "既定", "기본";
    outside_range: "Outside the allowed range", "超出允许范围", "超出允許範圍", "許可された範囲外です", "허용 범위를 벗어났습니다";
    rounds_a_minute_help: "Rounds a minute.", "每分钟发射的弹数。", "每分鐘發射的彈數。", "1分あたりの発射数。", "분당 발사 수.";
    input_unit: "Input unit", "输入单位", "輸入單位", "入力単位", "입력 단위";
    input_unit_hover: "The unit you type the fire rate in. The file always holds rounds a second.", "输入射速时使用的单位。文件中始终以每秒发数保存。", "輸入射速時使用的單位。檔案中一律以每秒發數儲存。", "発射速度を入力する単位です。ファイルには常に毎秒の値が保存されます。", "발사 속도를 입력할 단위입니다. 파일에는 항상 초당 발사 수로 저장됩니다.";
    per_second: "per second", "每秒", "每秒", "毎秒", "초당";
    held_with: "Held with", "持握方式", "持握方式", "持ち方", "파지 방식";
    one_hand: "One hand", "单手", "單手", "片手", "한 손";
    two_hands: "Two hands", "双手", "雙手", "両手", "양손";
    two_hand_note: "Scope on the right mouse button. Numbers you haven't set take the two-handed defaults.", "右键开镜。未设置的数值采用双手武器默认值。", "右鍵開鏡。未設定的數值採用雙手武器預設值。", "右クリックでスコープ。未設定の値は両手持ちの既定値になります。", "오른쪽 마우스 버튼으로 조준경을 봅니다. 설정하지 않은 값은 양손 기본값을 사용합니다.";
    one_hand_note: "Numbers you haven't set take the one-handed defaults.", "未设置的数值采用单手武器默认值。", "未設定的數值採用單手武器預設值。", "未設定の値は片手持ちの既定値になります。", "설정하지 않은 값은 한 손 기본값을 사용합니다.";
    no_second_hand: "This mod doesn't say where the left hand and the shoulder butt go. Check how it looks in the game.", "此模组未指定左手和枪托抵肩的位置。请在游戏中检查外观。", "此模組未指定左手和槍托抵肩的位置。請在遊戲中檢查外觀。", "このMODは左手と銃床の位置を指定していません。ゲーム内で見た目を確認してください。", "이 모드는 왼손과 개머리판이 닿는 위치를 지정하지 않았습니다. 게임에서 어떻게 보이는지 확인하세요.";
    fire_selector: "Fire selector", "射击模式", "射擊模式", "射撃モード", "사격 선택기";
    fire_selector_help: "The positions the gun's fire selector has.", "枪械快慢机可用的档位。", "槍械快慢機可用的檔位。", "銃のセレクターで選べるモード。", "총기 사격 선택기의 위치들입니다.";
    alternate_fire: "Alternate fire", "副武器开火", "副武器開火", "副兵装射撃", "보조 사격";
    alternate_fire_help: "Alternate fire on G. The game gives it to a gun only while points.muzzle2 is in its file. It fires from that point.", "按 G 发射的副武器。只有文件中存在 points.muzzle2 时游戏才会赋予它。炮弹从该点射出。", "按 G 發射的副武器。只有檔案中存在 points.muzzle2 時遊戲才會賦予它。砲彈從該點射出。", "G キーで切り替える副兵装。ファイルに points.muzzle2 があるときだけゲームが付与します。弾はその点から発射されます。", "G 키의 보조 사격입니다. 게임은 파일에 points.muzzle2가 있을 때만 총기에 이를 부여하며, 그 지점에서 발사됩니다.";
    alternate_fire_point: "Alternate fire point", "副武器发射点", "副武器發射點", "副兵装の発射点", "보조 사격 지점";
    alternate_fire_point_help: "Where alternate fire shoots from, in the gun's own frame. It starts at the main muzzle.", "副武器的射出位置，使用枪械自身坐标系。初始位于主炮口。", "副武器的射出位置，使用槍械自身座標系。初始位於主砲口。", "副兵装が発射される位置（銃自身の座標）。最初は主砲口にあります。", "보조 사격이 발사되는 위치로, 총기 자체 좌표계를 사용합니다. 주 총구에서 시작합니다.";
    scope_zoom: "Scope zoom", "瞄准镜倍率", "瞄準鏡倍率", "スコープ倍率", "조준경 배율";
    scope_help: "1 to 4 zoom levels, 2 to 30. Z steps through them.", "1 到 4 档倍率，每档 2 到 30。按 Z 切换。", "1 到 4 段倍率，每段 2 到 30。按 Z 切換。", "倍率は1～4段階、各2～30。Zキーで切り替えます。", "1~4단계 배율, 각 2~30. Z 키로 전환합니다.";
    remove: "Remove", "移除", "移除", "削除", "제거";
    add_level: "Add level", "添加档位", "新增段位", "段階を追加", "단계 추가";
    sound_fire: "Fire", "开火", "開火", "射撃", "발사";
    sound_fire_help: "Heard once a shot.", "每次射击播放一次。", "每次射擊播放一次。", "1発ごとに1回鳴ります。", "한 발 쏠 때마다 한 번 재생됩니다.";
    sound_reload: "Reload", "装填", "裝填", "リロード", "재장전";
    sound_reload_help: "Heard as the magazine change starts.", "开始更换弹匣时播放。", "開始更換彈匣時播放。", "マガジン交換の開始時に鳴ります。", "탄창 교체가 시작될 때 재생됩니다.";
    games_own: "Game's own", "游戏默认", "遊戲預設", "ゲーム標準", "게임 기본";
    copied_on_save: "\nCopied into the mod when you save.", "\n保存时复制到模组中。", "\n儲存時複製到模組中。", "\n保存時にMODへコピーされます。", "\n저장할 때 모드로 복사됩니다.";
    choose_file: "Choose file…", "选择文件…", "選擇檔案…", "ファイル選択…", "파일 선택…";
    choose_file_hover: "An .ogg, .wav or .mp3 of your own", "你自己的 .ogg、.wav 或 .mp3 文件", "你自己的 .ogg、.wav 或 .mp3 檔案", "手持ちの .ogg、.wav、.mp3", "직접 가진 .ogg, .wav 또는 .mp3 파일";
    sounds_note_own: "A file you choose is checked, then copied into the mod when you save.", "你选择的文件会先经过检查，保存时复制到模组中。", "你選擇的檔案會先經過檢查，儲存時複製到模組中。", "選んだファイルは確認後、保存時にMODへコピーされます。", "선택한 파일은 검사를 거친 뒤 저장할 때 모드로 복사됩니다.";
    sounds_note: "The menu has the game's sounds that the modding kit names. A file you choose is checked, then copied into the mod when you save.", "菜单中列出的是模组工具包里提到的游戏音效。你选择的文件会先经过检查，保存时复制到模组中。", "選單中列出的是模組工具包裡提到的遊戲音效。你選擇的檔案會先經過檢查，儲存時複製到模組中。", "メニューにはモッディングキットに記載されたゲーム内の音があります。選んだファイルは確認後、保存時にMODへコピーされます。", "메뉴에는 모딩 키트에 나온 게임 사운드가 있습니다. 선택한 파일은 검사를 거친 뒤 저장할 때 모드로 복사됩니다.";
    style: "Style", "类型", "類型", "タイプ", "유형";
    style_help: "plates: reactive plates fire when a block would break.\nedged: the bash cuts.", "反应装甲：格挡即将被击破时触发反应装甲板。\n刃缘：盾击带有切割效果。", "反應裝甲：格擋即將被擊破時觸發反應裝甲板。\n刃緣：盾擊帶有切割效果。", "リアクティブ装甲：ガードが破られそうになると装甲板が作動します。\n刃付き：シールドバッシュが斬撃になります。", "반응 장갑: 방어가 깨질 상황이 되면 반응 장갑판이 발동합니다.\n날카로운 날: 방패 강타에 절단 효과가 붙습니다.";
    style_plates: "plates", "反应装甲", "反應裝甲", "リアクティブ装甲", "반응 장갑";
    style_edged: "edged", "刃缘", "刃緣", "刃付き", "날카로운 날";
    plates: "Plates", "装甲板数", "裝甲板數", "装甲板の数", "장갑판";
    plates_help: "Charges. Only for the plates style.", "可用次数。仅用于反应装甲类型。", "可用次數。僅用於反應裝甲類型。", "使用回数。リアクティブ装甲タイプのみ。", "충전 횟수. 반응 장갑 유형에만 해당합니다.";
    block_lift: "Block lift", "格挡抬高", "格擋抬高", "ガード時の持ち上げ", "방어 높이";
    block_lift_help: "Metres the block pose lifts the shield. The Jian's is 1.4.", "格挡姿势将盾牌抬高的米数。Jian 的值为 1.4。", "格擋姿勢將盾牌抬高的公尺數。Jian 的值為 1.4。", "ガード姿勢でシールドを持ち上げる高さ（メートル）。Jian は 1.4。", "방어 자세에서 방패를 들어 올리는 높이(미터). Jian은 1.4입니다.";

    // The gun's numbers.
    stat_rate: "Fire rate", "射速", "射速", "発射速度", "발사 속도";
    stat_rate_help: "Rounds a second.", "每秒发射的弹数。", "每秒發射的彈數。", "1秒あたりの発射数。", "초당 발사 수.";
    stat_damage: "Damage", "伤害", "傷害", "ダメージ", "피해량";
    stat_damage_help: "Damage of each projectile.", "每个弹丸的伤害。", "每個彈丸的傷害。", "弾1発ごとのダメージ。", "발사체 하나당 피해량.";
    stat_pellets: "Pellets", "弹丸数", "彈丸數", "ペレット数", "탄환 수";
    stat_pellets_help: "Projectiles in each shot, for a shotgun. A shot uses one round.", "每次射击的弹丸数，用于霰弹枪。每次射击消耗一发弹药。", "每次射擊的彈丸數，用於霰彈槍。每次射擊消耗一發彈藥。", "1射ごとの弾数（ショットガン用）。1射で弾薬を1発使います。", "산탄총의 한 발당 발사체 수. 한 번 발사에 탄약 한 발을 사용합니다.";
    stat_spread: "Spread", "散布", "散佈", "集弾の広がり", "확산";
    stat_spread_help: "The cone of a single round, in radians. Two hands: the cone on AUTO.", "单发弹的散布锥角（弧度）。双手武器：AUTO 时的锥角。", "單發彈的散佈錐角（弧度）。雙手武器：AUTO 時的錐角。", "単発時の拡散角（ラジアン）。両手持ちでは AUTO 時の角度。", "한 발의 확산 원뿔(라디안). 양손 무기: AUTO일 때의 원뿔.";
    stat_speed: "Round speed", "弹速", "彈速", "弾速", "탄속";
    stat_speed_help: "Metres a second. A round lasts 2.2 seconds, so a slow one doesn't go far.", "米/秒。子弹存在 2.2 秒，慢速弹飞不远。", "公尺/秒。子彈存在 2.2 秒，慢速彈飛不遠。", "メートル毎秒。弾は2.2秒で消えるため、遅いと遠くまで届きません。", "초당 미터. 탄환은 2.2초 동안 존재하므로 느린 탄은 멀리 가지 않습니다.";
    stat_penetration: "Penetration", "穿透", "穿透", "貫通", "관통";
    stat_penetration_help: "Above 0 the round goes through what it hits and on to the next, until it's spent.", "大于 0 时子弹会穿过命中物并继续击中下一个目标，直到耗尽。", "大於 0 時子彈會穿過命中物並繼續擊中下一個目標，直到耗盡。", "0より大きいと弾は命中した物を貫き、力尽きるまで次の目標に向かいます。", "0보다 크면 탄환이 맞은 물체를 뚫고 다음 대상으로 계속 나아가며, 힘이 다하면 멈춥니다.";
    stat_magazine: "Magazine", "弹匣容量", "彈匣容量", "装弾数", "탄창";
    stat_magazine_help: "Rounds in a magazine.", "每个弹匣的弹数。", "每個彈匣的彈數。", "マガジン1本の弾数。", "탄창 하나의 탄 수.";
    stat_reload: "Reload time", "装填时间", "裝填時間", "リロード時間", "재장전 시간";
    stat_reload_help: "Seconds to change a magazine.", "更换弹匣所需秒数。", "更換彈匣所需秒數。", "マガジン交換にかかる秒数。", "탄창을 교체하는 데 걸리는 초.";
    stat_spares: "Spare magazines", "备用弹匣", "備用彈匣", "予備マガジン", "예비 탄창";
    stat_spares_help: "Spare magazines on each hip. One gun in hand uses both hips'.", "每侧腰部的备用弹匣数。单持一把枪时两侧都可使用。", "每側腰部的備用彈匣數。單持一把槍時兩側都可使用。", "左右の腰それぞれの予備数。銃を1丁だけ持つ場合は両側を使います。", "양쪽 허리 각각의 예비 탄창 수. 총을 한 자루 들면 양쪽 허리의 것을 모두 사용합니다.";
    stat_sway: "Sway", "晃动", "晃動", "照準の揺れ", "흔들림";
    stat_sway_help: "Degrees the aim wanders.", "瞄准漂移的角度。", "瞄準飄移的角度。", "照準がふらつく角度（度）。", "조준이 흔들리는 각도.";
    stat_kick: "Kick", "后坐力", "後座力", "反動", "반동";
    stat_kick_help: "How hard it kicks the view and the arm. It doesn't move your aim.", "对视角和手臂的后坐力度，不会移动瞄准点。", "對視角和手臂的後座力道，不會移動瞄準點。", "視点と腕に伝わる反動の強さ。照準は動きません。", "시점과 팔을 밀어내는 반동의 세기. 조준점은 움직이지 않습니다.";
    stat_bloom_rounds: "Bloom rounds", "扩散发数", "擴散發數", "最大拡散までの弾数", "확산 도달 발수";
    stat_bloom_rounds_help: "Rounds of held fire until the cone is at its widest.", "持续射击多少发后散布达到最大。", "持續射擊多少發後散佈達到最大。", "撃ち続けて拡散が最大になるまでの弾数。", "계속 발사했을 때 확산이 최대가 되는 발수.";
    stat_bloom: "Bloom", "扩散倍率", "擴散倍率", "最大拡散の倍率", "확산 배율";
    stat_bloom_help: "How wide that is: this many times the spread.", "最大散布为基础散布的多少倍。", "最大散佈為基礎散佈的多少倍。", "最大時の広がりを、基本の拡散の何倍にするか。", "최대 확산이 기본 확산의 몇 배인지.";

    // Dialogs, messages and errors.
    choose_sound: "Choose a sound", "选择音效", "選擇音效", "音声ファイルを選択", "사운드 선택";
    sound_filter: "Sound (.ogg, .wav, .mp3)", "音频 (.ogg, .wav, .mp3)", "音訊 (.ogg, .wav, .mp3)", "音声 (.ogg, .wav, .mp3)", "사운드 (.ogg, .wav, .mp3)";
    choose_pilots_dialog: "Choose the folder your pilot models are in", "选择存放驾驶员模型的文件夹", "選擇存放駕駛員模型的資料夾", "パイロットのモデルがあるフォルダーを選択", "파일럿 모델이 있는 폴더 선택";
    choose_game_dialog: "Choose the Never Die in Vain folder", "选择 Never Die in Vain 文件夹", "選擇 Never Die in Vain 資料夾", "Never Die in Vain のフォルダーを選択", "Never Die in Vain 폴더 선택";
    close_before_pilot_save: "Close the game before saving a pilot.", "保存驾驶员设置前请先关闭游戏。", "儲存駕駛員設定前請先關閉遊戲。", "パイロットの設定を保存する前にゲームを閉じてください。", "파일럿 설정을 저장하기 전에 게임을 닫으세요.";
    close_before_mod: "Close the game before changing a mod.", "修改模组前请先关闭游戏。", "修改模組前請先關閉遊戲。", "MODを変更する前にゲームを閉じてください。", "모드를 변경하기 전에 게임을 닫으세요.";
    close_before_pilots: "Close the game before switching custom pilots.", "切换自定义驾驶员前请先关闭游戏。", "切換自訂駕駛員前請先關閉遊戲。", "カスタムパイロットを切り替える前にゲームを閉じてください。", "사용자 지정 파일럿을 전환하기 전에 게임을 닫으세요.";
    close_before_delete: "Close the game before deleting.", "删除前请先关闭游戏。", "刪除前請先關閉遊戲。", "削除する前にゲームを閉じてください。", "삭제하기 전에 게임을 닫으세요.";
    read_again: "It has been read again.", "已重新读取。", "已重新讀取。", "読み直しました。", "다시 읽었습니다.";
    games_own_folder: "That is the game's own folder. Keep your models somewhere else.", "那是游戏自己的文件夹。请把模型放在别处。", "那是遊戲自己的資料夾。請把模型放在別處。", "それはゲーム自身のフォルダーです。モデルは別の場所に置いてください。", "그곳은 게임 자체의 폴더입니다. 모델은 다른 곳에 두세요.";
    profiles_not_read: "The mod profiles could not be read, so the mods folder was not changed.", "无法读取模组配置档，因此未改动模组文件夹。", "無法讀取模組設定檔，因此未變更模組資料夾。", "MODプロファイルを読み込めなかったため、MODフォルダーは変更していません。", "모드 프로필을 읽을 수 없어 모드 폴더를 변경하지 않았습니다.";
    running_no_launch: "The game is running, so the mods folder was not changed and nothing was launched. Close the game first; waiting updates are deployed when it exits.", "游戏正在运行，因此未改动模组文件夹，也未启动任何程序。请先关闭游戏；等待中的更新会在游戏退出后部署。", "遊戲執行中，因此未變更模組資料夾，也未啟動任何程式。請先關閉遊戲；等待中的更新會在遊戲結束後部署。", "ゲームが実行中のため、MODフォルダーは変更せず、何も起動していません。先にゲームを閉じてください。待機中の更新はゲーム終了後に配置されます。", "게임이 실행 중이라 모드 폴더를 변경하지 않았고 아무것도 실행하지 않았습니다. 먼저 게임을 닫으세요. 대기 중인 업데이트는 게임이 종료되면 배포됩니다.";
    game_started: "Game started.", "游戏已启动。", "遊戲已啟動。", "ゲームを起動しました。", "게임을 시작했습니다.";
    update_waiting: "update waiting: the game is running", "有更新等待中：游戏正在运行", "有更新等待中：遊戲執行中", "更新待機中：ゲームが実行中です", "업데이트 대기 중: 게임 실행 중";
    link_source_not_folder: "source is not a folder", "源不是文件夹", "來源不是資料夾", "元がフォルダーではありません", "원본이 폴더가 아닙니다";
    link_source_not_file: "source is not a file", "源不是文件", "來源不是檔案", "元がファイルではありません", "원본이 파일이 아닙니다";
    link_not_junction: "not a folder or junction", "不是文件夹或目录联接", "不是資料夾或目錄連接", "フォルダーでもジャンクションでもありません", "폴더나 정션이 아닙니다";
    link_not_plain_file: "not a plain file", "不是普通文件", "不是一般檔案", "通常のファイルではありません", "일반 파일이 아닙니다";
    link_not_copy: "is a link, not a copy", "是链接，而不是副本", "是連結，而不是副本", "コピーではなくリンクです", "복사본이 아니라 링크입니다";
    no_longer_ours: "no longer ours, left in place", "已不归本管理器管理，保留原处", "已不屬本管理器管理，保留原處", "管理対象ではなくなったため、そのままにしました", "더 이상 매니저 소유가 아니어서 그대로 두었습니다";
    refuse_reserved: "reserved by the game", "该名称由游戏保留", "該名稱由遊戲保留", "ゲームが予約している名前です", "게임이 예약한 이름입니다";
    refuse_name_taken: "a different entry with this name already exists in mods/", "mods/ 中已有同名的其他项目", "mods/ 中已有同名的其他項目", "mods/ に同じ名前の別の項目があります", "mods/에 같은 이름의 다른 항목이 이미 있습니다";
    refuse_replaced: "the entry in mods/ was replaced by something else", "mods/ 中的项目已被其他内容替换", "mods/ 中的項目已被其他內容取代", "mods/ 内の項目が別のものに置き換えられています", "mods/의 항목이 다른 내용으로 바뀌었습니다";
    refuse_appeared: "something appeared at this name in mods/", "mods/ 中该名称处出现了其他内容", "mods/ 中該名稱處出現了其他內容", "mods/ にこの名前のものが現れました", "mods/의 이 이름 위치에 다른 항목이 나타났습니다";
    refuse_unsafe_name: "this name would leave its folder", "此名称会超出其文件夹范围", "此名稱會超出其資料夾範圍", "この名前はフォルダーの外を指します", "이 이름은 해당 폴더를 벗어납니다";
    no_mod_json_folder: "no mod.json in the folder", "文件夹中没有 mod.json", "資料夾中沒有 mod.json", "フォルダーに mod.json がありません", "폴더에 mod.json이 없습니다";
    expected_zip: "expected a .zip or a folder", "需要 .zip 或文件夹", "需要 .zip 或資料夾", ".zip かフォルダーが必要です", ".zip 또는 폴더가 필요합니다";
    no_mod_json_zip: "no mod.json at the zip's root", "zip 根目录中没有 mod.json", "zip 根目錄中沒有 mod.json", "zipの直下に mod.json がありません", "zip 루트에 mod.json이 없습니다";
    not_in_the_mods_folder: "not in the mods folder", "不在模组文件夹中", "不在模組資料夾中", "MODフォルダー内にありません", "모드 폴더에 없습니다";
    mod_name_empty: "name is empty", "名称为空", "名稱為空", "名前が空です", "이름이 비어 있습니다";
    not_json_object: "the file is not a JSON object", "文件不是 JSON 对象", "檔案不是 JSON 物件", "ファイルがJSONオブジェクトではありません", "파일이 JSON 객체가 아닙니다";
    not_sound_type: "it is not an .ogg, .wav or .mp3 file", "它不是 .ogg、.wav 或 .mp3 文件", "它不是 .ogg、.wav 或 .mp3 檔案", ".ogg、.wav、.mp3 のいずれでもありません", ".ogg, .wav 또는 .mp3 파일이 아닙니다";
    damaged_audio: "it is damaged, or not audio at all", "文件已损坏或根本不是音频", "檔案已損毀或根本不是音訊", "壊れているか、音声ファイルではありません", "손상되었거나 오디오가 아닙니다";
    sound_too_long: "the sound is too long to decode", "音频过长，无法解码", "音訊過長，無法解碼", "音声が長すぎてデコードできません", "오디오가 너무 길어 디코딩할 수 없습니다";
    no_audio: "no audio in it", "其中没有音频", "其中沒有音訊", "音声が入っていません", "오디오가 들어 있지 않습니다";
    bad_codec: "the game can't play its codec (an .ogg must be Vorbis, not Opus)", "游戏无法播放其编码（.ogg 必须是 Vorbis，不能是 Opus）", "遊戲無法播放其編碼（.ogg 必須是 Vorbis，不能是 Opus）", "ゲームが再生できないコーデックです（.ogg は Opus ではなく Vorbis にしてください）", "게임이 이 코덱을 재생할 수 없습니다(.ogg는 Opus가 아닌 Vorbis여야 함)";
    game_not_found: "NDIV game folder not found", "未找到 NDIV 游戏文件夹", "找不到 NDIV 遊戲資料夾", "NDIV のゲームフォルダーが見つかりません", "NDIV 게임 폴더를 찾을 수 없습니다";

    // Contact sheets: window, queue and poster.
    contact_sheet: "Contact sheet", "联系表", "聯絡表", "コンタクトシート", "콘택트 시트";
    generate_contact_sheet: "Generate Contact Sheet", "生成联系表", "產生聯絡表", "コンタクトシートを生成", "콘택트 시트 생성";
    generate_contact_sheet_hover: "Generate a 360° contact sheet of the model in its rest pose, then preview it before saving", "生成模型静止姿势的 360° 联系表，并在保存前预览", "產生模型靜止姿勢的 360° 聯絡表，並在儲存前預覽", "モデルをレストポーズのまま 360° コンタクトシートにし、保存前にプレビューします", "모델의 정지 자세를 360° 콘택트 시트로 생성하고 저장 전에 미리 봅니다";
    sheet_save_jpg: "Save JPG…", "保存 JPG…", "儲存 JPG…", "JPG を保存…", "JPG 저장…";
    sheet_queue: "QUEUE", "队列", "佇列", "キュー", "대기열";
    sheet_no_sheet: "No contact sheet yet.", "还没有联系表。", "還沒有聯絡表。", "コンタクトシートはまだありません。", "아직 콘택트 시트가 없습니다.";
    sheet_no_sheet_hint: "Right-click a pilot or a Mod Editor item, then choose Generate Contact Sheet to preview it.", "右键点击驾驶员或模组编辑器中的物品，然后选择“生成联系表”进行预览。", "右鍵點擊駕駛員或模組編輯器中的物品，然後選擇「產生聯絡表」進行預覽。", "パイロットまたはMODエディターのアイテムを右クリックして「コンタクトシートを生成」を選ぶとプレビューできます。", "파일럿이나 모드 편집기 항목을 오른쪽 클릭한 다음 '콘택트 시트 생성'을 선택해 미리 보세요.";
    sheet_queue_empty: "Nothing is queued.", "队列中没有项目。", "佇列中沒有項目。", "キューは空です。", "대기열이 비어 있습니다.";
    sheet_clear_finished: "Clear finished", "清除已完成", "清除已完成", "完了分を消去", "완료된 항목 지우기";
    sheet_remove: "Remove", "移除", "移除", "削除", "제거";
    sheet_retry: "Retry", "重试", "重試", "再試行", "다시 시도";
    sheet_cancel: "Cancel", "取消", "取消", "キャンセル", "취소";
    sheet_cancelled: "Cancelled", "已取消", "已取消", "キャンセル済み", "취소됨";
    sheet_finished: "Ready", "已完成", "已完成", "完了", "완료됨";
    sheet_queued: "Queued", "排队中", "排隊中", "待機中", "대기 중";
    sheet_loading_model: "Loading the model…", "正在加载模型…", "正在載入模型…", "モデルを読み込み中…", "모델을 불러오는 중…";
    sheet_compositing: "Laying out the sheet…", "正在排版…", "正在排版…", "シートをレイアウト中…", "시트를 배치하는 중…";
    sheet_cancelling: "Cancelling…", "正在取消…", "正在取消…", "キャンセル中…", "취소하는 중…";
    sheet_library_empty: "the animation library has no clips", "动画库中没有片段", "動畫庫中沒有片段", "アニメーションライブラリにクリップがありません", "애니메이션 라이브러리에 클립이 없습니다";
    sheet_incompatible: "this pilot is not skinned to the shared pilot skeleton, so in-game clips cannot be applied", "此驾驶员未绑定到共用的驾驶员骨架，因此无法应用游戏内片段", "此駕駛員未綁定到共用的駕駛員骨架，因此無法套用遊戲內片段", "このパイロットは共通のパイロットスケルトンに割り当てられていないため、ゲーム内クリップを適用できません", "이 파일럿은 공용 파일럿 스켈레톤에 스키닝되지 않아 게임 내 클립을 적용할 수 없습니다";
    sheet_missing_clip: "this model no longer has that animation clip", "此模型已没有该动画片段", "此模型已沒有該動畫片段", "このモデルにはそのアニメーションクリップがありません", "이 모델에 더 이상 그 애니메이션 클립이 없습니다";
    sheet_export_title: "Save contact sheet as JPG", "保存联系表为 JPG", "儲存聯絡表為 JPG", "コンタクトシートを JPG として保存", "콘택트 시트를 JPG로 저장";
    sheet_no_gpu: "The graphics device is unavailable, so contact sheets cannot be generated right now.", "图形设备不可用，目前无法生成联系表。", "圖形裝置無法使用，目前無法產生聯絡表。", "グラフィックデバイスを利用できないため、現在はコンタクトシートを作成できません。", "그래픽 장치를 사용할 수 없어 지금은 콘택트 시트를 생성할 수 없습니다.";
    sheet_worker_stopped: "The contact sheet worker stopped unexpectedly.", "联系表生成线程意外停止。", "聯絡表產生執行緒意外停止。", "コンタクトシートの処理が予期せず停止しました。", "콘택트 시트 작업이 예기치 않게 중지되었습니다.";
    sheet_stale: "The model changed since this sheet was made. Generate it again, then save it to update the file.", "生成此联系表后模型已更改。请重新生成并保存以更新文件。", "產生此聯絡表後模型已變更。請重新產生並儲存以更新檔案。", "このシートを作成した後にモデルが変更されました。もう一度作成して保存すると更新されます。", "이 시트를 만든 뒤 모델이 변경되었습니다. 다시 생성한 다음 저장해 파일을 업데이트하세요.";
    sheet_kicker: "CONTACT SHEET", "模型联系表", "模型聯絡表", "コンタクトシート", "콘택트 시트";
    sheet_triangles: "Triangles", "三角形", "三角形", "三角形", "삼각형";
    sheet_materials: "Materials", "材质", "材質", "マテリアル", "재질";
    sheet_textures: "Textures", "贴图", "貼圖", "テクスチャ", "텍스처";
    sheet_rendered: "rendered", "渲染面数", "渲染面數", "描画ポリゴン", "렌더링됨";
    sheet_draw_calls: "Draw calls", "绘制调用", "繪製呼叫", "ドローコール", "드로우 콜";
    sheet_draw_calls_note: "one per mesh part, before batching", "每个网格部件一次，未合批", "每個網格部件一次，未合批", "メッシュパーツごとに1回（バッチ処理前）", "메시 파트당 1회, 배칭 전";
    sheet_vram: "Estimated VRAM usage", "预计显存占用", "預估顯示記憶體用量", "推定VRAM使用量", "예상 VRAM 사용량";
    sheet_vram_note: "uncompressed; in-game use may differ", "按未压缩计算，游戏内实际占用可能不同", "以未壓縮計算，遊戲內實際用量可能不同", "非圧縮での試算。ゲーム内では異なる場合あり", "비압축 기준, 게임 내 실제 사용량은 다를 수 있음";
    sheet_images: "images in the file", "文件内的图像", "檔案內的影像", "ファイル内の画像", "파일에 포함된 이미지";
    sheet_generated_by: "Generated by NDIV Mod Manager", "由 NDIV Mod Manager 生成", "由 NDIV Mod Manager 產生", "NDIV Mod Manager で作成", "NDIV Mod Manager로 생성";

    // Replacing a texture or a sound.
    replace_menu: "Replace a texture or sound", "替换贴图或声音", "取代貼圖或聲音", "テクスチャやサウンドを差し替え", "텍스처 또는 사운드 교체";
    replacements: "Replacements", "替换文件", "取代檔案", "差し替え", "교체 파일";
    replace_filter: "Filter the game's files", "筛选游戏文件", "篩選遊戲檔案", "ゲームのファイルを絞り込み", "게임 파일 필터";
    replace_no_list: "The game has not written its list of files yet. Start it once with this command, then open this again:", "游戏尚未写出文件列表。请用以下命令启动一次游戏，然后重新打开此窗口：", "遊戲尚未寫出檔案清單。請用以下指令啟動一次遊戲，然後重新開啟此視窗：", "ゲームがまだファイル一覧を書き出していません。次のコマンドで一度起動してから、もう一度開いてください：", "게임이 아직 파일 목록을 만들지 않았습니다. 다음 명령으로 한 번 실행한 뒤 다시 여세요:";
    not_replaceable: "the game can't take a plain file there", "游戏无法在该路径使用普通文件", "遊戲無法在該路徑使用一般檔案", "その場所には通常のファイルを使えません", "해당 경로에는 일반 파일을 쓸 수 없습니다";
    damaged_picture: "the picture is damaged", "图片已损坏", "圖片已損毀", "画像が壊れています", "그림이 손상되었습니다";
    wav_not_pcm: "a .wav must be PCM", ".wav 必须是 PCM 格式", ".wav 必須是 PCM 格式", ".wav は PCM である必要があります", ".wav는 PCM이어야 합니다";
    wav_not_radio: "a radio call clip must be 16-bit mono 24000 Hz PCM", "无线电呼叫片段必须是 16 位单声道 24000 Hz PCM", "無線電呼叫片段必須是 16 位元單聲道 24000 Hz PCM", "無線の呼び出し音声は 16 ビット、モノラル、24000 Hz の PCM である必要があります", "무전 호출 클립은 16비트 모노 24000 Hz PCM이어야 합니다";
    // A machine's page.
    armour_card: "Armour", "装甲", "裝甲", "装甲", "장갑";
    movement_card: "Movement", "机动", "機動", "機動", "기동";
    mounts_card: "Rack mounts", "挂架安装点", "掛架安裝點", "ラックのマウント", "랙 마운트";
    mount_left: "Left shoulder", "左肩", "左肩", "左肩", "왼쪽 어깨";
    mount_right: "Right shoulder", "右肩", "右肩", "右肩", "오른쪽 어깨";
    mount_switch: "Mount a rack", "安装挂架", "安裝掛架", "ラックを取り付ける", "랙 장착";
    mount_switch_help: "Lets the hangar offer a pauldron rack on this shoulder, from game 0.7.10.", "让机库可在此肩部提供肩甲挂架（游戏 0.7.10 起）。", "讓機庫可在此肩部提供肩甲掛架（遊戲 0.7.10 起）。", "格納庫でこの肩に肩部ラックを選べるようにします（ゲーム 0.7.10 以降）。", "격납고에서 이 어깨에 어깨 랙을 고를 수 있게 합니다(게임 0.7.10부터).";
    mount_offset: "Offset x, y, z", "偏移 x、y、z", "偏移 x、y、z", "位置のずれ x、y、z", "오프셋 x, y, z";
    mount_offset_help: "Metres from the pauldron's pivot. x is to the machine's right, y is up and the machine faces -z. The mount swings with the arm.", "距肩甲枢轴的米数。x 朝机体右侧，y 向上，机体朝向 -z。安装点随手臂摆动。", "距肩甲樞軸的公尺數。x 朝機體右側，y 向上，機體朝向 -z。安裝點隨手臂擺動。", "肩部装甲の軸からのメートル。x は機体の右、y は上で、機体は -z を向きます。マウントは腕と一緒に動きます。", "어깨 장갑 축에서의 거리(m)입니다. x는 기체의 오른쪽, y는 위이며 기체는 -z를 향합니다. 마운트는 팔과 함께 움직입니다.";
    mount_rot_help: "Degrees about x, y and z. Missiles leave along the rack's own -z.", "绕 x、y、z 轴的度数。导弹沿挂架自身的 -z 方向飞出。", "繞 x、y、z 軸的度數。飛彈沿掛架自身的 -z 方向飛出。", "x、y、z 軸まわりの角度。ミサイルはラック自身の -z 方向へ飛びます。", "x, y, z 축 기준 각도입니다. 미사일은 랙 자체의 -z 방향으로 나갑니다.";
    mount_copy: "Copy to other side", "复制到另一侧", "複製到另一側", "反対側にコピー", "반대쪽에 복사";
    mount_copy_help: "Gives the other shoulder the mirror image of this mount.", "让另一肩使用此安装点的镜像。", "讓另一肩使用此安裝點的鏡像。", "反対の肩にこのマウントを左右反転して設定します。", "다른 어깨에 이 마운트를 좌우 대칭으로 설정합니다.";
    mount_dropped: "The game drops this mount. Each offset must be within -10 to 10 and each rotation within -360 to 360.", "游戏会丢弃此安装点。偏移须在 -10 到 10 之间，旋转须在 -360 到 360 之间。", "遊戲會捨棄此安裝點。偏移須在 -10 到 10 之間，旋轉須在 -360 到 360 之間。", "ゲームはこのマウントを無視します。位置は -10～10、回転は -360～360 にしてください。", "게임이 이 마운트를 버립니다. 오프셋은 -10~10, 회전은 -360~360 안이어야 합니다.";
    mount_adjust_help: "Show this mount on the F-4 and drag the colored arrows to move it.", "在 F-4 上显示此安装点，拖动彩色箭头移动它。", "在 F-4 上顯示此安裝點，拖曳彩色箭頭移動它。", "F-4 上にこのマウントを表示し、色付きの矢印をドラッグして動かします。", "F-4에 이 마운트를 표시하고 색깔 있는 화살표를 끌어 옮깁니다.";
    mount_needs_kit: "Needs the F-4 body model from the modding kit in the game folder.", "需要游戏文件夹中模组工具包里的 F-4 机体模型。", "需要遊戲資料夾中模組工具包裡的 F-4 機體模型。", "ゲームフォルダーの MOD キットにある F-4 の機体モデルが必要です。", "게임 폴더의 모딩 키트에 있는 F-4 기체 모델이 필요합니다.";
    mount_fire: "Missiles", "导弹", "飛彈", "ミサイル", "미사일";
    arms_card: "Extra arms", "追加机械臂", "追加機械臂", "追加アーム", "추가 암";
    machine_fcs: "This machine aims with", "本机瞄准配置", "本機瞄準設定", "この機体の照準設定", "이 기체의 조준 설정";
    machine_fcs_help: "The profile PINTLE AUTO uses on the shoulder pylons, from game 0.7.10.", "肩部挂架的 PINTLE AUTO 使用的配置（游戏 0.7.10 起）。", "肩部掛架的 PINTLE AUTO 使用的設定檔（遊戲 0.7.10 起）。", "肩部パイロンの PINTLE AUTO が使うプロファイルです（ゲーム 0.7.10 以降）。", "어깨 파일런의 PINTLE AUTO가 쓰는 프로필입니다(게임 0.7.10부터).";
    add_left_arm: "Add left arm", "添加左臂", "新增左臂", "左アームを追加", "왼쪽 암 추가";
    add_right_arm: "Add right arm", "添加右臂", "新增右臂", "右アームを追加", "오른쪽 암 추가";
    arm_left: "Left arm", "左臂", "左臂", "左アーム", "왼쪽 암";
    arm_right: "Right arm", "右臂", "右臂", "右アーム", "오른쪽 암";
    remove_arm: "Remove", "移除", "移除", "削除", "제거";
    arm_part: "Hangs on", "安装于", "安裝於", "取り付け先", "장착 위치";
    arm_part_help: "The part of the body the arm moves with.", "机械臂随此部位移动。", "機械臂隨此部位移動。", "アームはこの部位と一緒に動きます。", "암은 이 부위와 함께 움직입니다.";
    part_torso: "Torso", "躯干", "軀幹", "胴体", "몸통";
    part_hips: "Hips", "腰部", "腰部", "腰", "허리";
    arm_offset: "Mount point", "安装点", "安裝點", "取り付け位置", "장착 지점";
    arm_offset_help: "Metres from the part's own origin, each within 10. x is to the machine's right, y is up and the machine faces -z.", "距该部位原点的米数，各轴在 10 以内。x 朝机体右侧，y 向上，机体朝向 -z。", "距該部位原點的公尺數，各軸在 10 以內。x 朝機體右側，y 向上，機體朝向 -z。", "部位の原点からのメートル。各軸 10 以内です。x は機体の右、y は上で、機体は -z を向きます。", "부위 원점에서의 거리(m)이며 각 축은 10 이내입니다. x는 기체의 오른쪽, y는 위이며 기체는 -z를 향합니다.";
    arm_rot_help: "Degrees about x, y and z. The mast rises along the mount's +y, and the gun faces its -z.", "绕 x、y、z 轴的度数。支柱沿安装点的 +y 方向伸出，枪口朝向其 -z。", "繞 x、y、z 軸的度數。支柱沿安裝點的 +y 方向伸出，槍口朝向其 -z。", "x、y、z 軸まわりの角度。マストは取り付け部の +y に伸び、銃は -z を向きます。", "x, y, z 축 기준 각도입니다. 마스트는 장착부의 +y 방향으로 뻗고 총은 -z를 향합니다.";
    arm_reach: "Reach", "伸展长度", "伸展長度", "リーチ", "뻗는 길이";
    arm_reach_help: "The length of the mast in metres. The gun sits at its tip.", "支柱长度（米）。枪位于其顶端。", "支柱長度（公尺）。槍位於其頂端。", "マストの長さ（m）。銃は先端に付きます。", "마스트 길이(m)입니다. 총은 끝에 달립니다.";
    arm_stow: "Stow angle", "收起角度", "收起角度", "格納角度", "수납 각도";
    arm_stow_help: "How far the mast swings back to stow, in degrees.", "收起时支柱向后摆动的角度。", "收起時支柱向後擺動的角度。", "格納時にマストが後ろへ回る角度です。", "수납할 때 마스트가 뒤로 젖혀지는 각도입니다.";
    arm_turn: "Turn", "水平转角", "水平轉角", "旋回", "좌우 회전";
    arm_turn_help: "The lowest and highest angle the gun turns from forward, in degrees. Positive is to the left.", "枪从正前方水平转动的最小和最大角度。正值向左。", "槍從正前方水平轉動的最小和最大角度。正值向左。", "銃が正面から旋回できる最小と最大の角度です。正の値は左です。", "총이 정면에서 좌우로 도는 최소와 최대 각도입니다. 양수는 왼쪽입니다.";
    arm_tilt: "Tilt", "俯仰", "俯仰", "俯仰", "상하 각도";
    arm_tilt_help: "The lowest and highest angle the gun points down and up, in degrees.", "枪俯仰的最小和最大角度。", "槍俯仰的最小和最大角度。", "銃が下と上を向ける最小と最大の角度です。", "총이 아래와 위로 향하는 최소와 최대 각도입니다.";
    arm_fcs: "Aim profile", "瞄准配置", "瞄準設定", "照準設定", "조준 설정";
    arm_fcs_help: "How well this arm aims by itself.", "此机械臂自动瞄准的能力。", "此機械臂自動瞄準的能力。", "このアームの自動照準の性能です。", "이 암의 자동 조준 성능입니다.";
    arm_dropped: "The game drops this arm. Each mount point number must be within -10 to 10 and each rotation within -360 to 360.", "游戏会丢弃此机械臂。安装点各值须在 -10 到 10 之间，旋转须在 -360 到 360 之间。", "遊戲會捨棄此機械臂。安裝點各值須在 -10 到 10 之間，旋轉須在 -360 到 360 之間。", "ゲームはこのアームを無視します。取り付け位置は -10～10、回転は -360～360 にしてください。", "게임이 이 암을 버립니다. 장착 지점은 -10~10, 회전은 -360~360 안이어야 합니다.";
    arm_turn_crossed: "Turn's first number is above its second, so the game uses its default.", "水平转角的第一个值大于第二个值，游戏将使用默认值。", "水平轉角的第一個值大於第二個值，遊戲將使用預設值。", "旋回の 1 つ目の値が 2 つ目より大きいため、ゲームは既定値を使います。", "좌우 회전의 첫 값이 둘째 값보다 커서 게임이 기본값을 씁니다.";
    arm_tilt_crossed: "Tilt's first number is above its second, so the game uses its default.", "俯仰的第一个值大于第二个值，游戏将使用默认值。", "俯仰的第一個值大於第二個值，遊戲將使用預設值。", "俯仰の 1 つ目の値が 2 つ目より大きいため、ゲームは既定値を使います。", "상하 각도의 첫 값이 둘째 값보다 커서 게임이 기본값을 씁니다.";
    arm_adjust_help: "Show this arm's mount on the F-4 and drag the colored arrows to move it.", "在 F-4 上显示此机械臂的安装点，拖动彩色箭头移动它。", "在 F-4 上顯示此機械臂的安裝點，拖曳彩色箭頭移動它。", "F-4 上にこのアームの取り付け位置を表示し、色付きの矢印をドラッグして動かします。", "F-4에 이 암의 장착 지점을 표시하고 색깔 있는 화살표를 끌어 옮깁니다.";
    arm_fire: "Gun forward", "枪口朝向", "槍口朝向", "銃の正面", "총 정면";
    fcs_profiles_title: "FCS PROFILES", "火控配置", "火控設定檔", "FCS プロファイル", "FCS 프로필";
    badge_fcs: "FCS", "火控", "火控", "FCS", "FCS";
    add_fcs: "FCS profiles", "火控配置", "火控設定檔", "FCS プロファイル", "FCS 프로필";
    fcs_profile: "Profile", "配置", "設定檔", "プロファイル", "프로필";
    fcs_new_hint: "New profile name", "新配置名称", "新設定檔名稱", "新しいプロファイル名", "새 프로필 이름";
    fcs_new: "New profile", "新建配置", "新增設定檔", "新規プロファイル", "새 프로필";
    fcs_remove: "Remove profile", "删除配置", "刪除設定檔", "プロファイルを削除", "프로필 삭제";
    fcs_standard_note: "standard is the game's own profile. Changing it changes every machine.", "standard 是游戏自带的配置。更改它会影响所有机体。", "standard 是遊戲內建的設定檔。變更它會影響所有機體。", "standard はゲーム本来のプロファイルです。変更するとすべての機体に影響します。", "standard는 게임 기본 프로필입니다. 바꾸면 모든 기체에 적용됩니다.";
    fcs_id_empty: "Type a name.", "请输入名称。", "請輸入名稱。", "名前を入力してください。", "이름을 입력하세요.";
    fcs_id_too_long: "A name has 40 characters at most.", "名称最多 40 个字符。", "名稱最多 40 個字元。", "名前は40文字までです。", "이름은 최대 40자입니다.";
    fcs_id_note: "The game reads about and names that start with _ as notes.", "游戏将 about 和以 _ 开头的名称视为备注。", "遊戲將 about 和以 _ 開頭的名稱視為備註。", "ゲームは about と _ で始まる名前をメモとして扱います。", "게임은 about과 _로 시작하는 이름을 메모로 읽습니다.";
    fcs_id_taken: "There is already a profile with that name.", "已有同名配置。", "已有同名設定檔。", "同じ名前のプロファイルがあります。", "같은 이름의 프로필이 있습니다.";
    fcs_aiming_card: "Aiming", "瞄准", "瞄準", "照準", "조준";
    fcs_choosing_card: "Choosing a target", "目标选择", "目標選擇", "目標の選択", "표적 선택";
    fcs_classes_card: "BETA classes", "BETA 级别", "BETA 級別", "BETA の級", "BETA 등급";
    fcs_class: "BETA class", "BETA 级别", "BETA 級別", "BETA の級", "BETA 등급";
    fcs_score: "Score", "分值", "分值", "評価値", "점수";
    fcs_range: "Range", "射程", "射程", "射程", "사거리";
    fcs_never: "never", "从不", "從不", "撃たない", "안 쏨";
    fcs_classes_note: "A class needs a score and a range to be fired on. A range of 0 stops fire on it.", "级别同时有分值和射程才会被射击。射程设为 0 即停止射击。", "級別同時有分值和射程才會被射擊。射程設為 0 即停止射擊。", "評価値と射程の両方がある級だけを撃ちます。射程を 0 にすると撃ちません。", "점수와 사거리가 모두 있는 등급만 쏩니다. 사거리를 0으로 하면 쏘지 않습니다.";
    fcs_scan: "Look for targets every", "搜索目标间隔", "搜索目標間隔", "索敵の間隔", "표적 탐색 간격";
    fcs_scan_help: "Seconds between looks for targets.", "两次搜索目标之间的秒数。", "兩次搜索目標之間的秒數。", "目標を探す間隔（秒）です。", "표적을 찾는 간격(초)입니다.";
    fcs_los: "Clear-line checks a look", "每次视线检查数", "每次視線檢查數", "1回の射線確認数", "탐색당 사선 확인 수";
    fcs_los_help: "How many targets it checks for a clear line each look, the best first.", "每次搜索时按优先顺序检查多少个目标的视线。", "每次搜索時按優先順序檢查多少個目標的視線。", "索敵ごとに、評価の高い順で射線を確認する目標の数です。", "탐색할 때마다 점수가 높은 순으로 사선을 확인하는 표적 수입니다.";
    fcs_slew: "Turn speed", "转动速度", "轉動速度", "旋回速度", "회전 속도";
    fcs_slew_help: "Degrees a second the gun turns to follow its target.", "枪跟随目标每秒转动的度数。", "槍跟隨目標每秒轉動的度數。", "銃が目標を追う1秒あたりの角度です。", "총이 표적을 따라 1초에 도는 각도입니다.";
    fcs_fire: "Fires within", "开火角度", "開火角度", "射撃開始角度", "사격 허용 각도";
    fcs_fire_help: "It fires once the barrel is this near the target.", "枪管与目标的夹角小于此值时开火。", "槍管與目標的夾角小於此值時開火。", "銃身が目標にこの角度まで近づくと撃ちます。", "총열이 표적에 이만큼 가까워지면 쏩니다.";
    fcs_settle: "Hold after switching", "换目标后停火", "換目標後停火", "切替後の待機", "표적 전환 후 대기";
    fcs_settle_help: "Seconds it holds fire after switching to a target far off its aim.", "切换到偏离较远的目标后停火的秒数。", "切換到偏離較遠的目標後停火的秒數。", "照準から大きく離れた目標に切り替えた後、射撃を待つ秒数です。", "조준에서 멀리 떨어진 표적으로 바꾼 뒤 사격을 멈추는 시간(초)입니다.";
    fcs_spread: "Extra spread", "额外散布", "額外散布", "追加の拡散", "추가 탄퍼짐";
    fcs_spread_help: "Radians the rounds open wider than the gun's own spread.", "在枪本身散布之上增加的弧度。", "在槍本身散布之上增加的弧度。", "銃本来の拡散に加わるラジアンです。", "총 자체의 탄퍼짐에 더해지는 라디안입니다.";
    fcs_grace: "Gives up after", "放弃目标时间", "放棄目標時間", "追跡をやめる時間", "표적 포기 시간";
    fcs_grace_help: "Seconds a target can be out of sight or reach before it is given up.", "目标脱离视线或射界多少秒后放弃。", "目標脫離視線或射界多少秒後放棄。", "目標が見えない、または届かない状態がこの秒数続くと追跡をやめます。", "표적이 보이지 않거나 닿지 않는 상태가 이 시간(초) 이어지면 포기합니다.";
    fcs_keep: "Keeps target unless", "保持目标倍率", "保持目標倍率", "目標を保持する倍率", "표적 유지 배수";
    fcs_keep_help: "It keeps its target unless another scores this many times more.", "除非另一目标的分值高出此倍数，否则保持当前目标。", "除非另一目標的分值高出此倍數，否則保持目前目標。", "別の目標の評価がこの倍数を超えない限り、今の目標を保ちます。", "다른 표적의 점수가 이 배수만큼 높지 않으면 현재 표적을 유지합니다.";
    fcs_split: "Second gun splits at", "第二门炮分火阈值", "第二門砲分火閾值", "2門目が分かれる割合", "두 번째 총 분산 기준";
    fcs_split_help: "The second gun takes another target if it scores at least this share of the best one.", "若另一目标的分值达到最佳目标的此比例，第二门炮会攻击它。", "若另一目標的分值達到最佳目標的此比例，第二門砲會攻擊它。", "別の目標の評価が最良のこの割合以上なら、2門目はそれを狙います。", "다른 표적의 점수가 최고 표적의 이 비율 이상이면 두 번째 총이 그 표적을 맡습니다.";
    fcs_flank: "Fires on a Destroyer within", "突击级射击角度", "突擊級射擊角度", "突撃級を撃つ角度", "돌격급 사격 각도";
    fcs_flank_help: "A Destroyer-class is fired on only this far off its nose. 0 is never.", "只在突击级正面偏离此角度以内时射击。0 表示从不。", "只在突擊級正面偏離此角度以內時射擊。0 表示從不。", "突撃級は正面からこの角度の範囲でのみ撃ちます。0 は撃ちません。", "돌격급은 정면에서 이 각도 안에서만 쏩니다. 0이면 쏘지 않습니다.";
    fcs_close: "Close range", "近距离范围", "近距離範圍", "接近距離", "근접 거리";
    fcs_close_help: "A Grappler- or Tank-class closing inside this range scores the close bonus.", "在此距离内逼近的要击级或战车级获得近距离加分。", "在此距離內逼近的要擊級或戰車級獲得近距離加分。", "この距離内で接近する要撃級と戦車級に接近ボーナスが付きます。", "이 거리 안에서 다가오는 요격급과 전차급은 근접 보너스를 받습니다.";
    fcs_close_bonus: "Close bonus", "近距离加分", "近距離加分", "接近ボーナス", "근접 보너스";
    fcs_close_bonus_help: "Added to the score of a Grappler- or Tank-class closing inside the close range.", "加到近距离内逼近的要击级或战车级的分值上。", "加到近距離內逼近的要擊級或戰車級的分值上。", "接近距離内で迫る要撃級と戦車級の評価に加えます。", "근접 거리 안에서 다가오는 요격급과 전차급의 점수에 더합니다.";
    fcs_charge: "Charging Laser bonus", "照射中光线级加分", "照射中光線級加分", "照射中の光線級ボーナス", "조사 중 광선급 보너스";
    fcs_charge_help: "Added to the score of a Laser-class that is irradiating you.", "加到正在照射你的光线级的分值上。", "加到正在照射你的光線級的分值上。", "自機を照射している光線級の評価に加えます。", "자신을 조사 중인 광선급의 점수에 더합니다.";
    fcs_ahead: "Ahead bias", "前方偏重", "前方偏重", "前方優先", "전방 우선";
    fcs_ahead_help: "At speed, a target ahead scores up to this share more and one behind this much less.", "高速时，前方目标的分值最多增加此比例，后方目标减少同样比例。", "高速時，前方目標的分值最多增加此比例，後方目標減少同樣比例。", "高速時、前方の目標は最大でこの割合だけ評価が上がり、後方は同じだけ下がります。", "고속일 때 전방 표적은 최대 이 비율만큼 점수가 오르고 후방 표적은 그만큼 내려갑니다.";
    fcs_ahead_from: "Bias starts at", "偏重起始速度", "偏重起始速度", "優先の開始速度", "우선 시작 속도";
    fcs_ahead_from_help: "The speed at which the ahead bias starts.", "开始偏重前方的速度。", "開始偏重前方的速度。", "前方優先が始まる速度です。", "전방 우선이 시작되는 속도입니다.";
    fcs_ahead_full: "Bias full at", "偏重最大速度", "偏重最大速度", "優先が最大の速度", "우선 최대 속도";
    fcs_ahead_full_help: "The speed at which the ahead bias is in full.", "前方偏重达到最大的速度。", "前方偏重達到最大的速度。", "前方優先が最大になる速度です。", "전방 우선이 최대가 되는 속도입니다.";
    add_mounts: "Add mounts to a machine…", "为机体添加安装点…", "為機體新增安裝點…", "機体にマウントを追加…", "기체에 마운트 추가…";
    body_skeleton_unreadable: "the kit's F-4 skeleton could not be read", "无法读取工具包中的 F-4 骨架", "無法讀取工具包中的 F-4 骨架", "キットの F-4 の骨格を読み込めませんでした", "키트의 F-4 골격을 읽을 수 없습니다";
    drag_card: "Drag", "阻力", "阻力", "抗力", "항력";
    same_sides: "Same both sides", "左右相同", "左右相同", "左右同じ", "좌우 동일";
    separate_sides: "Separate", "分别设置", "分別設定", "左右別々", "좌우 개별";
    armour_torso: "Torso", "躯干", "軀幹", "胴体", "동체";
    armour_head: "Head", "头部", "頭部", "頭部", "머리";
    armour_back: "Back plate", "背部装甲板", "背部裝甲板", "背部装甲板", "후면 장갑판";
    armour_arms: "Arms", "双臂", "雙臂", "両腕", "양팔";
    armour_l_arm: "Left arm", "左臂", "左臂", "左腕", "왼팔";
    armour_r_arm: "Right arm", "右臂", "右臂", "右腕", "오른팔";
    armour_legs: "Legs", "双腿", "雙腿", "両脚", "양다리";
    armour_l_leg: "Left leg", "左腿", "左腿", "左脚", "왼다리";
    armour_r_leg: "Right leg", "右腿", "右腿", "右脚", "오른다리";
    armour_jumps: "Jump units", "跳跃单元", "跳躍單元", "跳躍ユニット", "도약 유닛";
    armour_l_jump: "Left jump unit", "左跳跃单元", "左跳躍單元", "左跳躍ユニット", "왼쪽 도약 유닛";
    armour_r_jump: "Right jump unit", "右跳跃单元", "右跳躍單元", "右跳躍ユニット", "오른쪽 도약 유닛";
    armour_pintles: "Pylon mounts", "挂架基座", "掛架基座", "パイロン基部", "파일런 마운트";
    armour_l_pintle: "Left pylon mount", "左挂架基座", "左掛架基座", "左パイロン基部", "왼쪽 파일런 마운트";
    armour_r_pintle: "Right pylon mount", "右挂架基座", "右掛架基座", "右パイロン基部", "오른쪽 파일런 마운트";
    move_on_foot: "On foot", "步行", "步行", "歩行", "보행";
    move_skim: "Skim", "贴地滑行", "貼地滑行", "地表滑走", "지면 활주";
    move_jump_mode: "Jump mode", "跳跃模式", "跳躍模式", "ジャンプモード", "점프 모드";
    move_noe: "NOE", "NOE", "NOE", "NOE", "NOE";
    move_dash_heat: "Dash and heat", "冲刺与热量", "衝刺與熱量", "ダッシュと熱", "대시와 열";
    walk_speed: "Walk speed", "步行速度", "步行速度", "歩行速度", "걷기 속도";
    run_speed: "Run speed", "奔跑速度", "奔跑速度", "走行速度", "달리기 속도";
    ground_accel: "Acceleration", "加速", "加速", "加速", "가속";
    turn: "Turn", "转向", "轉向", "旋回", "선회";
    jump: "Jump", "跳跃", "跳躍", "ジャンプ", "점프";
    hop: "Sidestep hop", "侧向跳步", "側向跳步", "サイドステップ", "사이드스텝";
    skim_speed: "Skim speed", "滑行速度", "滑行速度", "滑走速度", "활주 속도";
    skim_accel: "Skim acceleration", "滑行加速", "滑行加速", "滑走加速", "활주 가속";
    hover_speed: "Speed", "速度", "速度", "速度", "속도";
    hover_top: "Speed with Shift", "按住 Shift 速度", "按住 Shift 速度", "Shift時の速度", "Shift 속도";
    hover_accel: "Acceleration", "加速", "加速", "加速", "가속";
    hover_boost: "Shift push", "Shift 推力", "Shift 推力", "Shiftの推力", "Shift 추진력";
    hover_brake: "Brake", "制动", "制動", "ブレーキ", "제동";
    climb: "Climb", "爬升", "爬升", "上昇", "상승";
    jink: "Jet jink", "喷射急闪", "噴射急閃", "噴射回避", "분사 회피";
    noe_speed: "Top speed", "最高速度", "最高速度", "最高速度", "최고 속도";
    noe_accel: "Thrust", "推力", "推力", "推力", "추력";
    noe_turn: "Turn", "转向", "轉向", "旋回", "선회";
    noe_carve: "Path follows nose", "航迹跟随机首", "航跡跟隨機首", "機首への追従", "기수 추종";
    noe_strafe: "Strafe", "横移", "橫移", "横移動", "좌우 이동";
    noe_brake: "Brake", "制动", "制動", "ブレーキ", "제동";
    roll_rate: "Roll", "滚转", "滾轉", "ロール", "롤";
    dash: "Dash reach", "冲刺距离", "衝刺距離", "ダッシュ距離", "대시 거리";
    dash_heat: "Dash heat", "冲刺热量", "衝刺熱量", "ダッシュの発熱", "대시 발열";
    burn: "Propellant use", "推进剂消耗", "推進劑消耗", "推進剤消費", "추진제 소모";
    heat: "Boost heating", "加力升温", "加力升溫", "ブーストの加熱", "부스트 가열";
    cool: "Cooling", "冷却", "冷卻", "冷却", "냉각";
    drag_fwd: "Drag, nose first", "机首向前阻力", "機首向前阻力", "前進時の抗力", "전진 항력";
    drag_side: "Drag, sideways slide", "侧滑阻力", "側滑阻力", "横滑りの抗力", "옆미끄럼 항력";
    drag_trial_note: "Drag works only with AIR DRAG (TRIAL) on in the game.", "阻力仅在游戏中开启 AIR DRAG (TRIAL) 时生效。", "阻力僅在遊戲中開啟 AIR DRAG (TRIAL) 時生效。", "抗力はゲームで AIR DRAG (TRIAL) をオンにしたときだけ働きます。", "항력은 게임에서 AIR DRAG (TRIAL)을 켰을 때만 적용됩니다.";
    rack_drag_note: "The game doesn't count a rack's drag yet.", "游戏目前尚未计算挂架的阻力。", "遊戲目前尚未計算掛架的阻力。", "ゲームはラックの空気抵抗をまだ計算しません。", "게임은 아직 랙의 공기 저항을 계산하지 않습니다.";
    no_kit_drag: "The kit has no file for this machine, so the game's own drag for it is unknown.", "工具包中没有此机体的文件，因此无法得知游戏为它设定的阻力。", "工具包中沒有此機體的檔案，因此無法得知遊戲為它設定的阻力。", "キットにこの機体のファイルがないため、ゲーム側の抗力は不明です。", "키트에 이 기체의 파일이 없어 게임의 항력 값은 알 수 없습니다.";
    players_only: "Only players' machines use these values. AI wingmen keep the standard ones.", "只有玩家的机体使用这些数值。AI 僚机保持标准值。", "只有玩家的機體使用這些數值。AI 僚機維持標準值。", "これらの値を使うのはプレイヤーの機体だけです。AI僚機は標準値のままです。", "이 값은 플레이어의 기체에만 적용됩니다. AI 윙맨은 표준값을 유지합니다.";
    add_machines: "Machines", "机体", "機體", "機体", "기체";
}

filled! {
    scripts_on(n: usize): "{n} on", "已开启 {n} 个", "已開啟 {n} 個", "{n} 件オン", "{n}개 켜짐";
    script_dialog_title(name: &str): "Let {name} run code?", "允许 {name} 运行代码吗？", "要允許 {name} 執行程式碼嗎？", "{name} にコードの実行を許可しますか？", "{name}의 코드 실행을 허용할까요?";
    built_on(machine: &str): "Built on the {machine}", "基于 {machine}", "基於 {machine}", "ベース機体：{machine}", "기반 기체: {machine}";
    inherited_value(value: &str): "inherited {value}", "继承：{value}", "繼承：{value}", "継承：{value}", "상속: {value}";
    old_custom_tsf(version: &str, since: &str): "The game is {version}. These settings need {since} or newer.", "当前游戏为 {version}。这些设置需要 {since} 或更新版本。", "目前遊戲為 {version}。這些設定需要 {since} 或更新版本。", "ゲームは {version} です。これらの設定には {since} 以降が必要です。", "게임은 {version}입니다. 이 설정에는 {since} 이상이 필요합니다.";
    old_nozzle_shape(version: &str, since: &str): "The game is {version}. Roll, width and thickness need {since} or newer.", "当前游戏为 {version}。翻滚、宽度和厚度需要 {since} 或更新版本。", "目前遊戲為 {version}。翻滾、寬度和厚度需要 {since} 或更新版本。", "ゲームは {version} です。ロール、幅、厚みには {since} 以降が必要です。", "게임은 {version}입니다. 롤, 너비, 두께에는 {since} 이상이 필요합니다.";
    needs_version(since: &str): "Needs game {since} or newer.", "需要游戏 {since} 或更新版本。", "需要遊戲 {since} 或更新版本。", "ゲーム {since} 以降が必要です。", "게임 {since} 이상이 필요합니다.";
    tab_user_files(on: usize, n: usize): "User files ({on}/{n})", "用户文件 ({on}/{n})", "使用者檔案 ({on}/{n})", "ユーザーファイル ({on}/{n})", "사용자 파일 ({on}/{n})";
    mp_must_match(n: usize): "Mods that must match the other players: {n}", "需要与其他玩家一致的模组：{n}", "需要與其他玩家一致的模組：{n}", "他のプレイヤーと一致が必要なMOD: {n}", "다른 플레이어와 일치해야 하는 모드: {n}";
    mp_differences(n: usize): "Differences from the pasted list: {n}", "与粘贴列表的差异：{n}", "與貼上清單的差異：{n}", "貼り付けたリストとの違い: {n}", "붙여넣은 목록과의 차이: {n}";
    mp_and_more(first: &str, n: usize): "{first}, +{n} more", "{first}，另有 {n} 个", "{first}，另有 {n} 個", "{first} ほか {n} 件", "{first} 외 {n}개";
    mp_only_yours_group(n: usize): "Only on your PC ({n})", "仅影响自己（{n}）", "僅影響自己（{n}）", "自分だけに反映（{n}）", "나에게만 적용 ({n})";
    mp_off_group(n: usize): "Off ({n})", "已关闭（{n}）", "已關閉（{n}）", "オフ（{n}）", "꺼짐 ({n})";
    mp_get_version(version: &str): "get {version}", "获取 {version}", "取得 {version}", "{version} を入手", "{version} 받기";
    mp_wrong_game(name: &str, made: &str): "{name} was made for game {made}. The game will skip it.", "{name} 是为游戏 {made} 制作的，游戏会跳过它。", "{name} 是為遊戲 {made} 製作的，遊戲會略過它。", "{name} はゲーム {made} 向けです。ゲームは読み込みません。", "{name}은(는) 게임 {made}용입니다. 게임이 건너뜁니다.";
    mp_missing_need(name: &str, needs: &str): "{name} needs {needs}, which will not load. The game will skip it.", "{name} 需要 {needs}，但它不会加载。游戏会跳过该模组。", "{name} 需要 {needs}，但它不會載入。遊戲會略過該模組。", "{name} に必要な {needs} が読み込まれないため、ゲームはスキップします。", "{name}에 필요한 {needs}이(가) 로드되지 않아 게임이 건너뜁니다.";
    mp_duplicate(id: &str): "Two mods in your mods folder have the id {id}. Only one of them is used.", "模组文件夹中有两个 id 为 {id} 的模组，只会使用其中一个。", "模組資料夾中有兩個 id 為 {id} 的模組，只會使用其中一個。", "MODフォルダーに id {id} のMODが2つあります。使われるのは片方だけです。", "모드 폴더에 id가 {id}인 모드가 두 개 있습니다. 하나만 사용됩니다.";
    mp_not_ticked(name: &str): "{name} is not ticked in the game's MODS menu. Tick it there and restart the game.", "{name} 未在游戏的 MODS 菜单中勾选。请勾选后重启游戏。", "{name} 未在遊戲的 MODS 選單中勾選。請勾選後重新啟動遊戲。", "{name} はゲームのMODSメニューでチェックされていません。チェックして再起動してください。", "{name}이(가) 게임의 MODS 메뉴에서 체크되어 있지 않습니다. 체크하고 게임을 다시 시작하세요.";
    mp_added_by_hand(name: &str): "{name} is in the game's mods folder but was not added through the manager, so it is not compared. Drop it onto the manager to include it.", "{name} 在游戏的 mods 文件夹中，但不是通过管理器添加的，因此不参与比较。把它拖到管理器上即可纳入。", "{name} 在遊戲的 mods 資料夾中，但不是透過管理員新增的，因此不參與比較。把它拖到管理員上即可納入。", "{name} はゲームの mods フォルダーにありますが、マネージャーで追加していないため比較されません。マネージャーにドロップすると含まれます。", "{name}은(는) 게임의 mods 폴더에 있지만 관리자로 추가하지 않아 비교되지 않습니다. 관리자에 끌어 놓으면 포함됩니다.";
    mp_unreadable(name: &str): "{name} could not be read, so it is not compared.", "无法读取 {name}，因此不参与比较。", "無法讀取 {name}，因此不參與比較。", "{name} を読み込めないため比較されません。", "{name}을(를) 읽을 수 없어 비교되지 않습니다.";
    mp_order(above: &str, below: &str): "The other player loads {above} above {below}. Both change the same file, and your order differs.", "对方让 {above} 排在 {below} 之上。两者修改同一文件，而你的顺序不同。", "對方讓 {above} 排在 {below} 之上。兩者修改同一檔案，而你的順序不同。", "相手は {above} を {below} より上で読み込みます。同じファイルを変更するのに順序が違います。", "상대는 {above}을(를) {below}보다 위에서 로드합니다. 같은 파일을 바꾸는데 순서가 다릅니다.";
    mp_other_game(theirs: &str, yours: &str): "This list is from game {theirs}. You have {yours}. Both players need the same version.", "该列表来自游戏 {theirs}，你的是 {yours}。双方需要相同版本。", "該清單來自遊戲 {theirs}，你的是 {yours}。雙方需要相同版本。", "このリストはゲーム {theirs} のものです。あなたは {yours} です。同じバージョンが必要です。", "이 목록은 게임 {theirs}의 것이고 내 게임은 {yours}입니다. 같은 버전이 필요합니다.";
    old_game_user_files(v: &str, since: &str): "The game is {v}. Translations and music need {since} or newer.", "游戏版本为 {v}。翻译和音乐需要 {since} 或更新版本。", "遊戲版本為 {v}。翻譯和音樂需要 {since} 或更新版本。", "ゲームは {v} です。翻訳と音楽には {since} 以降が必要です。", "게임은 {v}입니다. 번역과 음악에는 {since} 이상이 필요합니다.";
    delete_translations_q(n: usize): "Delete {n} translations?", "删除 {n} 个翻译文件？", "刪除 {n} 個翻譯檔？", "翻訳ファイルを {n} 件削除しますか？", "번역 {n}개를 삭제할까요?";
    delete_translations_menu(n: usize): "Delete {n} translations…", "删除 {n} 个翻译文件…", "刪除 {n} 個翻譯檔…", "翻訳ファイルを {n} 件削除…", "번역 {n}개 삭제…";
    delete_music_q(n: usize): "Delete {n} songs?", "删除 {n} 首歌曲？", "刪除 {n} 首歌曲？", "曲を {n} 件削除しますか？", "노래 {n}곡을 삭제할까요?";
    delete_music_menu(n: usize): "Delete {n} songs…", "删除 {n} 首歌曲…", "刪除 {n} 首歌曲…", "曲を {n} 件削除…", "노래 {n}곡 삭제…";
    translations_in(n: usize): "Translations added to the game: {n}.", "已加入游戏的翻译：{n} 个。", "已加入遊戲的翻譯：{n} 個。", "ゲームに入れた翻訳：{n} 件。", "게임에 추가한 번역: {n}개.";
    translations_out(n: usize): "Translations taken out of the game: {n}.", "已从游戏中移出的翻译：{n} 个。", "已從遊戲中移出的翻譯：{n} 個。", "ゲームから外した翻訳：{n} 件。", "게임에서 뺀 번역: {n}개.";
    deleted_translations(n: usize): "Translations deleted: {n}.", "已删除翻译：{n} 个。", "已刪除翻譯：{n} 個。", "削除した翻訳：{n} 件。", "삭제한 번역: {n}개.";
    music_in(n: usize): "Songs added to the game: {n}.", "已加入游戏的歌曲：{n} 首。", "已加入遊戲的歌曲：{n} 首。", "ゲームに入れた曲：{n} 曲。", "게임에 추가한 노래: {n}곡.";
    music_out(n: usize): "Songs taken out of the game: {n}.", "已从游戏中移出的歌曲：{n} 首。", "已從遊戲中移出的歌曲：{n} 首。", "ゲームから外した曲：{n} 曲。", "게임에서 뺀 노래: {n}곡.";
    deleted_music(n: usize): "Songs deleted: {n}.", "已删除歌曲：{n} 首。", "已刪除歌曲：{n} 首。", "削除した曲：{n} 曲。", "삭제한 노래: {n}곡.";
    added_translation(name: &str): "Added {name}. Tick it to use it.", "已添加 {name}。勾选后即可使用。", "已新增 {name}。勾選後即可使用。", "{name} を追加しました。使うにはチェックを入れてください。", "{name}을(를) 추가했습니다. 사용하려면 체크하세요.";
    added_music(name: &str): "Added {name} and switched it on.", "已添加 {name} 并启用。", "已新增 {name} 並啟用。", "{name} を追加して有効にしました。", "{name}을(를) 추가하고 켰습니다.";
    added_music_waiting(name: &str): "Added {name}. It will switch on when the game closes.", "已添加 {name}。游戏关闭后会自动启用。", "已新增 {name}。遊戲關閉後會自動啟用。", "{name} を追加しました。ゲームを閉じると有効になります。", "{name}을(를) 추가했습니다. 게임을 닫으면 켜집니다.";
    updated_file(name: &str): "Updated {name}.", "已更新 {name}。", "已更新 {name}。", "{name} を更新しました。", "{name}을(를) 업데이트했습니다.";
    not_a_user_file(path: &dyn Display): "{path}: not a .po, .ogg, .wav or .mp3 file", "{path}：不是 .po、.ogg、.wav 或 .mp3 文件", "{path}：不是 .po、.ogg、.wav 或 .mp3 檔案", "{path}：.po、.ogg、.wav、.mp3 のいずれでもありません", "{path}: .po, .ogg, .wav 또는 .mp3 파일이 아닙니다";
    songs_moved(n: usize, place: &str): "Songs moved to {place}: {n}.", "已移至“{place}”的歌曲：{n} 首。", "已移至「{place}」的歌曲：{n} 首。", "「{place}」に移した曲：{n} 曲。", "{place}(으)로 옮긴 노래: {n}곡.";
    song_already_there(name: &str): "{name} is already in that music folder; rename or remove one", "该音乐文件夹中已有 {name}，请重命名或删除其中一个", "該音樂資料夾中已有 {name}，請重新命名或刪除其中一個", "{name} はその音楽フォルダーにすでにあります。どちらかの名前を変えるか削除してください", "{name}이(가) 해당 음악 폴더에 이미 있습니다. 이름을 바꾸거나 하나를 제거하세요";
    also_ticked(ids: &str): "Also ticked, because they are needed: {ids}.", "因被依赖而一并勾选：{ids}。", "因被相依而一併勾選：{ids}。", "必要なため、次もチェックしました：{ids}。", "필요하므로 함께 체크됨: {ids}.";
    also_unticked(ids: &str): "Also unticked, because they need it: {ids}.", "因依赖它而一并取消勾选：{ids}。", "因相依於它而一併取消勾選：{ids}。", "これを必要とするため、次のチェックも外しました：{ids}。", "이 모드가 필요하므로 함께 체크 해제됨: {ids}.";
    mod_rivals(names: &str): "Conflicts with: {names}", "与以下模组冲突：{names}", "與以下模組衝突：{names}", "競合しているMOD：{names}", "충돌하는 모드: {names}";
    mod_needs(ids: &str): "needs: {ids}", "依赖：{ids}", "相依：{ids}", "必要なMOD：{ids}", "필요한 모드: {ids}";
    mod_unmet(ids: &str): "The game will skip this mod. Not installed, not ticked, or skipped too: {ids}", "游戏会跳过此模组。以下模组未安装、未勾选或同样会被跳过：{ids}", "遊戲會略過此模組。以下模組未安裝、未勾選或同樣會被略過：{ids}", "ゲームはこのMODを読み込みません。未導入、未チェック、または同じく読み込まれないMOD：{ids}", "게임이 이 모드를 건너뜁니다. 설치되지 않았거나, 체크되지 않았거나, 함께 건너뛰는 모드: {ids}";
    file_in_both(name: &str): "{name} in the game differs from the one in your User Dropbox folder; rename or remove one", "游戏中的 {name} 与 User Dropbox 文件夹中的不同，请重命名或删除其中一个", "遊戲中的 {name} 與 User Dropbox 資料夾中的不同，請重新命名或刪除其中一個", "ゲーム内の {name} は User Dropbox フォルダーのものと内容が違います。どちらかの名前を変えるか削除してください", "게임의 {name}이(가) User Dropbox 폴더의 것과 다릅니다. 이름을 바꾸거나 하나를 제거하세요";
    version_hover(dir: &dyn Display, file: &str): "{dir}\nGame version read from {file}", "{dir}\n游戏版本读取自 {file}", "{dir}\n遊戲版本讀取自 {file}", "{dir}\nゲームバージョンは {file} から取得", "{dir}\n게임 버전을 {file}에서 읽음";
    tab_mods(n: usize): "Mods ({n})", "模组 ({n})", "模組 ({n})", "MOD ({n})", "모드 ({n})";
    tab_pilots(on: usize, n: usize): "Custom Pilots ({on}/{n})", "自定义驾驶员 ({on}/{n})", "自訂駕駛員 ({on}/{n})", "カスタムパイロット ({on}/{n})", "사용자 지정 파일럿 ({on}/{n})";
    game_version_is(version: &str): "Game version {version}", "游戏版本 {version}", "遊戲版本 {version}", "ゲームバージョン {version}", "게임 버전 {version}";
    manager_version(version: &str): "Mod manager {version}", "模组管理器 {version}", "模組管理器 {version}", "MODマネージャー {version}", "모드 매니저 {version}";
    delete_one(name: &str): "Delete {name}?", "删除 {name}？", "刪除 {name}？", "{name} を削除しますか？", "{name}을(를) 삭제할까요?";
    delete_mods_q(n: usize): "Delete {n} mods?", "删除 {n} 个模组？", "刪除 {n} 個模組？", "{n} 個のMODを削除しますか？", "모드 {n}개를 삭제할까요?";
    delete_pilots_q(n: usize): "Delete {n} pilots?", "删除 {n} 名驾驶员？", "刪除 {n} 名駕駛員？", "{n} 人のパイロットを削除しますか？", "파일럿 {n}명을 삭제할까요?";
    delete_mods_menu(n: usize): "Delete {n} mods…", "删除 {n} 个模组…", "刪除 {n} 個模組…", "{n} 個のMODを削除…", "모드 {n}개 삭제…";
    delete_pilots_menu(n: usize): "Delete {n} pilots…", "删除 {n} 名驾驶员…", "刪除 {n} 名駕駛員…", "{n} 人のパイロットを削除…", "파일럿 {n}명 삭제…";
    file_conflicts(n: usize, s: &str): "⚠ {n} file conflict{s}", "⚠ {n} 个文件冲突", "⚠ {n} 個檔案衝突", "⚠ ファイル競合 {n} 件", "⚠ 파일 충돌 {n}개";
    in_mods_folder(n: usize): "{n} in the game's mods folder", "游戏模组文件夹中有 {n} 个", "遊戲模組資料夾中有 {n} 個", "ゲームのMODフォルダーに {n} 件", "게임 모드 폴더에 {n}개";
    updates_waiting(n: usize): "{n} update(s) waiting", "{n} 个更新等待中", "{n} 個更新等待中", "更新待ち {n} 件", "업데이트 대기 중 {n}개";
    selected(n: usize): "{n} selected", "已选 {n} 项", "已選 {n} 項", "{n} 件選択中", "{n}개 선택됨";
    mod_hover(description: &str, id: &str, version: &str, game: &str): "{description}\n\nid: {id}   version: {version}   made for game version: {game}", "{description}\n\nid：{id}   版本：{version}   适用游戏版本：{game}", "{description}\n\nid：{id}   版本：{version}   適用遊戲版本：{game}", "{description}\n\nid：{id}   バージョン：{version}   対応ゲームバージョン：{game}", "{description}\n\nid: {id}   버전: {version}   대상 게임 버전: {game}";
    linked_count(n: usize): "{n} linked", "已链接 {n} 个", "已連結 {n} 個", "{n} 件リンク中", "{n}개 링크됨";
    conflicts_warning(n: usize, s: &str): "⚠ {n} conflict{s} between ticked mods. Some of their changes will be overwritten.", "⚠ 已勾选的模组之间有 {n} 个冲突，部分更改会被覆盖。", "⚠ 已勾選的模組之間有 {n} 個衝突，部分變更會被覆寫。", "⚠ チェックしたMODの間に競合が {n} 件あります。一部の変更は上書きされます。", "⚠ 체크한 모드 사이에 충돌이 {n}개 있습니다. 일부 변경 사항이 덮어써집니다.";
    lower_patch_wins(path: &str, keys: &str): "{path}\nMore than one mod's patch sets these. The mod lower in the game's MODS list wins:\n\n{keys}", "{path}\n多个模组的补丁设置了以下项目。以游戏 MODS 列表中靠下的模组为准：\n\n{keys}", "{path}\n多個模組的修補檔設定了以下項目。以遊戲 MODS 清單中較下方的模組為準：\n\n{keys}", "{path}\n複数のMODのパッチが次の項目を設定しています。ゲームの MODS 一覧で下にあるMODが優先されます：\n\n{keys}", "{path}\n여러 모드의 패치가 다음 항목을 설정합니다. 게임의 MODS 목록에서 아래에 있는 모드가 우선합니다:\n\n{keys}";
    lower_wins(path: &str): "{path}\nThe mod lower in the game's MODS list wins this file.", "{path}\n游戏 MODS 列表中靠下的模组决定此文件。", "{path}\n遊戲 MODS 清單中較下方的模組決定此檔案。", "{path}\nゲームの MODS 一覧で下にあるMODのファイルが使われます。", "{path}\n게임의 MODS 목록에서 아래에 있는 모드가 이 파일을 결정합니다.";
    rename_title(name: &str): "Rename {name}", "重命名 {name}", "重新命名 {name}", "{name} の名前を変更", "{name} 이름 바꾸기";
    delete_profile_q(name: &str): "Delete the profile {name}?", "删除配置档 {name}？", "刪除設定檔 {name}？", "プロファイル {name} を削除しますか？", "프로필 {name}을(를) 삭제할까요?";
    cant_show_model(why: &str): "Can't show this model: {why}", "无法显示此模型：{why}", "無法顯示此模型：{why}", "このモデルを表示できません：{why}", "이 모델을 표시할 수 없습니다: {why}";
    limit_rate(min: f64, max: f64, all: f64): "The game's limit: the range is {min} to {max}, and pellets times rate can't pass {all}.", "游戏限制：范围为 {min} 到 {max}，且弹丸数 × 射速不能超过 {all}。", "遊戲限制：範圍為 {min} 到 {max}，且彈丸數 × 射速不能超過 {all}。", "ゲームの制限：範囲は {min}～{max} で、ペレット数×発射速度は {all} を超えられません。", "게임 제한: 범위는 {min}에서 {max}까지이며, 탄환 수 × 발사 속도는 {all}을(를) 넘을 수 없습니다.";
    limit_rpm(min: f64, max: f64, all: f64): "The game's limit: the range is {min} to {max}, and pellets times rate can't pass {all}.", "游戏限制：范围为 {min} 到 {max}，且弹丸数 × 射速不能超过 {all}。", "遊戲限制：範圍為 {min} 到 {max}，且彈丸數 × 射速不能超過 {all}。", "ゲームの制限：範囲は {min}～{max} で、ペレット数×発射速度は {all} を超えられません。", "게임 제한: 범위는 {min}에서 {max}까지이며, 탄환 수 × 발사 속도는 {all}을(를) 넘을 수 없습니다.";
    plates_range(min: i64, max: i64): "Charges, {min} to {max}. Only for the plates style.", "可用次数，{min} 到 {max}。仅用于反应装甲类型。", "可用次數，{min} 到 {max}。僅用於反應裝甲類型。", "使用回数（{min}～{max}）。リアクティブ装甲タイプのみ。", "충전 횟수, {min}에서 {max}까지. 반응 장갑 유형에만 해당합니다.";
    no_kit(path: &dyn Display): "Couldn't read the modding kit's limits from {path}. Nothing here is checked, so a value may be outside the game's range.", "无法从 {path} 读取模组工具包的限制。此处的数值未经检查，可能超出游戏允许的范围。", "無法從 {path} 讀取模組工具包的限制。此處的數值未經檢查，可能超出遊戲允許的範圍。", "{path} からモッディングキットの制限を読み込めませんでした。値は確認されないため、ゲームの範囲外になる可能性があります。", "{path}에서 모딩 키트의 제한을 읽을 수 없습니다. 여기서는 아무것도 검사하지 않으므로 값이 게임 범위를 벗어날 수 있습니다.";
    stat_help(help: &str, min: f64, max: f64, default: f64): "{help}\n{min} to {max}. The game's own: {default}.", "{help}\n范围 {min} 到 {max}。游戏默认：{default}。", "{help}\n範圍 {min} 到 {max}。遊戲預設：{default}。", "{help}\n範囲 {min}～{max}。ゲーム標準：{default}。", "{help}\n{min}에서 {max}까지. 게임 기본값: {default}.";
    strain_follows(leader: &str): "Follows {leader} until you set it", "设置前跟随{leader}", "設定前跟隨{leader}", "設定するまで{leader}に従います", "설정하기 전까지 {leader}을(를) 따릅니다";
    game_value(value: &str): "game: {value}", "游戏：{value}", "遊戲：{value}", "ゲーム：{value}", "게임: {value}";
    mod_id(id: &str): "Id: {id}", "ID：{id}", "ID：{id}", "ID：{id}", "ID: {id}";
    id_reserved(id: &str): "The game keeps the name \"{id}\" for itself.", "名称“{id}”由游戏保留。", "名稱「{id}」由遊戲保留。", "「{id}」という名前はゲームが使っています。", "\"{id}\" 이름은 게임이 사용합니다.";
    no_game_files(path: &dyn Display): "Found no game guns or shields in {path}.", "在 {path} 中未找到游戏的枪械或盾牌。", "在 {path} 中找不到遊戲的槍械或盾牌。", "{path} にゲームの銃やシールドがありません。", "{path}에서 게임의 총기나 방패를 찾지 못했습니다.";
    uses(value: &str): "uses {value}", "实际 {value}", "實際 {value}", "実際 {value}", "실제 {value}";
    old_game(version: &str, since: &str): "The game is {version}. Pellets, round speed, reload, sounds, scope and the handling numbers need {since} or newer.", "当前游戏为 {version}。弹丸数、弹速、装填、音效、瞄准镜和操控数值需要 {since} 或更新版本。", "目前遊戲為 {version}。彈丸數、彈速、裝填、音效、瞄準鏡和操控數值需要 {since} 或更新版本。", "ゲームは {version} です。ペレット数、弾速、リロード、サウンド、スコープ、操作性の値には {since} 以降が必要です。", "게임은 {version}입니다. 탄환 수, 탄속, 재장전, 사운드, 조준경 및 조작성 수치에는 {since} 이상이 필요합니다.";
    pylon_old_game(version: &str, since: &str): "The game is {version}. It offers a gun on a back pylon from {since}.", "当前游戏为 {version}。从 {since} 起才能在背部挂架上装备枪械。", "目前遊戲為 {version}。從 {since} 起才能在背部掛架上裝備槍械。", "ゲームは {version} です。背部パイロンへの銃の装備は {since} 以降です。", "게임은 {version}입니다. 후방 파일런에 총을 장착하는 기능은 {since}부터입니다.";
    patch_note(target: &str): "A patch: it changes only the keys it names in {target}. The editor has no form for it yet.", "这是补丁：它只更改 {target} 中它列出的键。编辑器暂时没有它的编辑表单。", "這是修補檔：它只變更 {target} 中它列出的鍵。編輯器暫時沒有它的編輯表單。", "これはパッチです。{target} のうち、指定したキーだけを変更します。エディターに編集フォームはまだありません。", "패치입니다. {target}에서 지정한 키만 변경합니다. 편집기에는 아직 편집 양식이 없습니다.";
    old_projectile(version: &str, since: &str): "The game is {version}. Projectile settings need {since} or newer.", "当前游戏为 {version}。弹体设置需要 {since} 或更新版本。", "目前遊戲為 {version}。彈體設定需要 {since} 或更新版本。", "ゲームは {version} です。弾体の設定には {since} 以降が必要です。", "게임은 {version}입니다. 발사체 설정에는 {since} 이상이 필요합니다.";
    old_hangar(version: &str, since: &str): "The game is {version}. The hangar tab, research locks and drag need {since} or newer.", "当前游戏为 {version}。机库分类、研发解锁和阻力需要 {since} 或更新版本。", "目前遊戲為 {version}。機庫分類、研發解鎖和阻力需要 {since} 或更新版本。", "ゲームは {version} です。格納庫のタブ、研究による解禁、空気抵抗には {since} 以降が必要です。", "게임은 {version}입니다. 격납고 탭, 연구 해금, 공기 저항에는 {since} 이상이 필요합니다.";
    research_missing(id: &str): "No installed mod has research named {id}, so this item stays locked.", "已安装的模组中没有名为 {id} 的研发项目，因此此装备会一直处于锁定状态。", "已安裝的模組中沒有名為 {id} 的研發項目，因此此裝備會一直處於鎖定狀態。", "インストール済みのMODに {id} という研究がないため、この装備は解禁されません。", "설치된 모드에 {id}라는 연구가 없으므로 이 장비는 계속 잠겨 있습니다.";
    unnamed_machine(id: &str): "TSF {id}", "战术机 {id}", "戰術機 {id}", "戦術機 {id}", "전술기 {id}";
    grade_row(grades: &str): "Grade {grades}", "评级 {grades}", "評級 {grades}", "評価 {grades}", "등급 {grades}";
    locked_by(name: &str, node: &str): "{name} (locked by {node})", "{name}（已由 {node} 锁定）", "{name}（已由 {node} 鎖定）", "{name}（{node} で解禁）", "{name} ({node}에서 해금)";
    from_mod(name: &str, mod_name: &str): "{name} ({mod_name})", "{name}（{mod_name}）", "{name}（{mod_name}）", "{name}（{mod_name}）", "{name} ({mod_name})";
    points_from(points: &str, mod_name: &str): "{points} comes from {mod_name}. Players need that mod too.", "{points} 来自 {mod_name}。玩家也需要该模组。", "{points} 來自 {mod_name}。玩家也需要該模組。", "{points} は {mod_name} のものです。プレイヤーにはそのMODも必要です。", "{points}은(는) {mod_name}의 것입니다. 플레이어에게 그 모드도 필요합니다.";
    points_unknown(points: &str, node: &str): "No mod defines the points {points}, so {node} can't be researched.", "没有模组定义点数 {points}，因此无法研发 {node}。", "沒有模組定義點數 {points}，因此無法研發 {node}。", "ポイント {points} を定義するMODがないため、{node} は研究できません。", "포인트 {points}을(를) 정의한 모드가 없어 {node}은(는) 연구할 수 없습니다.";
    node_missing(node: &str, wanted: &str): "{node} needs {wanted}, and no node has that name.", "{node} 需要 {wanted}，但没有该节点。", "{node} 需要 {wanted}，但沒有該節點。", "{node} には {wanted} が必要ですが、そのノードはありません。", "{node}에는 {wanted}이(가) 필요하지만 그런 노드가 없습니다.";
    node_needs_itself(node: &str): "{node} needs itself, so it can't be researched.", "{node} 以自身为前置，因此无法研发。", "{node} 以自身為前置，因此無法研發。", "{node} は自分自身が前提のため、研究できません。", "{node}은(는) 자기 자신이 선행이라 연구할 수 없습니다.";
    nodes_loop(names: &str): "{names} need each other, so none of them can be researched.", "{names} 互为前置，因此都无法研发。", "{names} 互為前置，因此都無法研發。", "{names} は互いが前提のため、どれも研究できません。", "{names}은(는) 서로가 선행이라 모두 연구할 수 없습니다.";
    old_research(version: &str, since: &str): "The game is {version}. These settings need {since} or newer.", "当前游戏为 {version}。这些设置需要 {since} 或更新版本。", "目前遊戲為 {version}。這些設定需要 {since} 或更新版本。", "ゲームは {version} です。これらの設定には {since} 以降が必要です。", "게임은 {version}입니다. 이 설정에는 {since} 이상이 필요합니다.";
    save_item_first(name: &str): "Save or discard your changes to {name} first.", "请先保存或放弃对 {name} 的更改。", "請先儲存或放棄對 {name} 的變更。", "先に {name} の変更を保存するか破棄してください。", "먼저 {name}의 변경 사항을 저장하거나 버리세요.";
    old_racks(version: &str, since: &str): "The game is {version}. Racks need {since} or newer.", "当前游戏为 {version}。挂架需要 {since} 或更新版本。", "目前遊戲為 {version}。掛架需要 {since} 或更新版本。", "ゲームは {version} です。ラックには {since} 以降が必要です。", "게임은 {version}입니다. 랙에는 {since} 이상이 필요합니다.";
    rack_cannot_fire(kind: &str): "A rack can't fire {kind}. The game skips this rack. Pick Missile or Explosive.", "挂架无法发射 {kind}。游戏会跳过此挂架。请选择导弹或爆炸弹。", "掛架無法發射 {kind}。遊戲會略過此掛架。請選擇飛彈或爆炸彈。", "ラックは {kind} を撃てません。ゲームはこのラックを読み飛ばします。ミサイルか炸裂弾を選んでください。", "랙은 {kind}을(를) 발사할 수 없습니다. 게임이 이 랙을 건너뜁니다. 미사일이나 폭발탄을 고르세요.";
    unknown_projectile_kind(kind: &str): "The file's kind, {kind}, is not one the manager knows. It is kept until you pick one.", "文件中的类型 {kind} 无法识别。在您选择类型之前会保持原样。", "檔案中的類型 {kind} 無法辨識。在您選擇類型之前會保持原樣。", "ファイルの種類 {kind} は未対応です。種類を選ぶまでそのまま保持します。", "파일의 종류 {kind}은(는) 매니저가 모르는 값입니다. 종류를 고를 때까지 그대로 둡니다.";
    old_pilot_style(version: &str, since: &str): "The game is {version}. Fighting style needs {since} or newer.", "当前游戏为 {version}。战斗风格需要 {since} 或更新版本。", "目前遊戲為 {version}。戰鬥風格需要 {since} 或更新版本。", "ゲームは {version} です。戦闘スタイルには {since} 以降が必要です。", "게임은 {version}입니다. 전투 스타일에는 {since} 이상이 필요합니다.";
    old_lock_on(version: &str, since: &str): "The game is {version}. Lock-on settings need {since} or newer.", "当前游戏为 {version}。锁定设置需要 {since} 或更新版本。", "目前遊戲為 {version}。鎖定設定需要 {since} 或更新版本。", "ゲームは {version} です。ロックオンの設定には {since} 以降が必要です。", "게임은 {version}입니다. 록온 설정에는 {since} 이상이 필요합니다.";
    unknown_target_class(name: &str): "{name} (unknown)", "{name}（未知）", "{name}（未知）", "{name}（不明）", "{name} (알 수 없음)";
    old_game_files(version: &str, since: &str): "The game is {version}. This file needs {since} or newer.", "当前游戏为 {version}。此文件需要 {since} 或更新版本。", "目前遊戲為 {version}。此檔案需要 {since} 或更新版本。", "ゲームは {version} です。このファイルには {since} 以降が必要です。", "게임은 {version}입니다. 이 파일에는 {since} 이상이 필요합니다.";
    presses_left(left: u8, s: &str): "Press {left} more time{s} to enable Mod Editor", "再按 {left} 次即可启用模组编辑器", "再按 {left} 次即可啟用模組編輯器", "あと {left} 回押すとMODエディターが有効になります", "{left}번 더 누르면 모드 편집기가 활성화됩니다";
    rolled_back(names: &str): "Rolled back an unfinished change: {names}", "已回滚未完成的更改：{names}", "已回復未完成的變更：{names}", "未完了の変更を取り消しました：{names}", "완료되지 않은 변경 사항을 되돌렸습니다: {names}";
    links_restored(pilots: usize, files: usize): "Game folder changed. Restored pilots: {pilots}, user files: {files}.", "游戏文件夹已更改。已恢复 {pilots} 名驾驶员、{files} 个用户文件。", "遊戲資料夾已變更。已還原 {pilots} 名駕駛員、{files} 個使用者檔案。", "ゲームフォルダーが変わりました。パイロット {pilots} 人、ユーザーファイル {files} 件を元に戻しました。", "게임 폴더가 변경되었습니다. 파일럿 {pilots}명, 사용자 파일 {files}개를 복원했습니다.";
    restore_waiting(pilots: usize, files: usize): "Waiting for the game to close to restore pilots: {pilots}, user files: {files}.", "游戏关闭后将恢复 {pilots} 名驾驶员和 {files} 个用户文件。", "遊戲關閉後將還原 {pilots} 名駕駛員和 {files} 個使用者檔案。", "ゲーム終了後にパイロット {pilots} 人とユーザーファイル {files} 件を元に戻します。", "게임이 종료되면 파일럿 {pilots}명과 사용자 파일 {files}개를 복원합니다.";
    restore_unreachable(pilots: usize, files: usize): "Not restored yet because the source cannot be reached. Pilots: {pilots}, user files: {files}.", "来源无法访问，尚未恢复。驾驶员：{pilots}，用户文件：{files}。", "來源無法存取，尚未還原。駕駛員：{pilots}，使用者檔案：{files}。", "元のファイルにアクセスできないため、まだ戻していません。パイロット：{pilots}、ユーザーファイル：{files}。", "원본에 접근할 수 없어 아직 복원하지 않았습니다. 파일럿: {pilots}, 사용자 파일: {files}.";
    not_restored(name: &str): "{name} was not restored: the new game folder already has one of that name.", "未恢复 {name}：新的游戏文件夹中已有同名项。", "未還原 {name}：新的遊戲資料夾中已有同名項目。", "{name} は元に戻していません。新しいゲームフォルダーに同じ名前のものがあります。", "{name}을(를) 복원하지 않았습니다. 새 게임 폴더에 같은 이름이 이미 있습니다.";
    profile_applied(name: &str, on: usize, s: &str): "Profile {name}: {on} mod{s} ticked. Launch applies it.", "配置档 {name}：已勾选 {on} 个模组。启动时应用。", "設定檔 {name}：已勾選 {on} 個模組。啟動時套用。", "プロファイル {name}：MOD {on} 件にチェック。起動時に適用されます。", "프로필 {name}: 모드 {on}개 체크됨. 실행 시 적용됩니다.";
    refreshed(mods: usize, linked: usize, pilots: usize): "Refreshed: {mods} mods, {linked} linked, {pilots} pilots.", "已刷新：{mods} 个模组，{linked} 个已链接，{pilots} 名驾驶员。", "已重新整理：{mods} 個模組，{linked} 個已連結，{pilots} 名駕駛員。", "更新しました：MOD {mods} 件、リンク {linked} 件、パイロット {pilots} 人。", "새로고침됨: 모드 {mods}개, 링크됨 {linked}개, 파일럿 {pilots}명.";
    saved_pilot(name: &str): "Saved {name}.", "已保存 {name}。", "已儲存 {name}。", "{name} を保存しました。", "{name}을(를) 저장했습니다.";
    not_in_folder_now(id: &str): "{id} is not in the mods folder right now", "{id} 目前不在模组文件夹中", "{id} 目前不在模組資料夾中", "{id} は現在MODフォルダーにありません", "{id}이(가) 지금 모드 폴더에 없습니다";
    saved_item(what: &str, name: &str): "Saved {what} in {name}.", "已在 {name} 中保存 {what}。", "已在 {name} 中儲存 {what}。", "{name} の {what} を保存しました。", "{name}의 {what}을(를) 저장했습니다.";
    restore_item_q(name: &str): "Restore the original {name}?", "要恢复 {name} 的原始文件吗？", "要復原 {name} 的原始檔案嗎？", "{name} をオリジナルに戻しますか？", "{name}을(를) 원본으로 복원할까요?";
    overwrite_q(name: &str): "Overwrite the defaults for {name}?", "要覆盖 {name} 的默认值吗？", "要覆蓋 {name} 的預設值嗎？", "{name} のデフォルトを上書きしますか？", "{name}의 기본값을 덮어쓸까요?";
    defaults_overwritten(what: &str): "Saved the current values of {what} as its new default.", "已将 {what} 的当前数值保存为新的默认值。", "已將 {what} 的目前數值儲存為新的預設值。", "{what} の現在の値を新しいデフォルトとして保存しました。", "{what}의 현재 값을 새 기본값으로 저장했습니다.";
    restored_item(what: &str, name: &str): "Restored {what} in {name}.", "已在 {name} 中恢复 {what}。", "已在 {name} 中復原 {what}。", "{name} の {what} を元に戻しました。", "{name}의 {what}을(를) 복원했습니다.";
    saved_manifest(name: &str): "Saved mod.json in {name}.", "已保存 {name} 的 mod.json。", "已儲存 {name} 的 mod.json。", "{name} の mod.json を保存しました。", "{name}의 mod.json을 저장했습니다.";
    item_and_manifest(id: &str): "{id} and mod.json", "{id} 和 mod.json", "{id} 和 mod.json", "{id} と mod.json", "{id} 및 mod.json";
    needs_full(max: usize): "A mod can need at most {max} mods.", "一个模组最多只能依赖 {max} 个模组。", "一個模組最多只能相依 {max} 個模組。", "必要なMODは {max} 件までです。", "필요한 모드는 최대 {max}개까지입니다.";
    needs_old_game(version: &str, since: &str): "The game is {version}. It reads the mods a mod needs from {since}.", "当前游戏为 {version}。从 {since} 起才会读取模组的依赖。", "目前遊戲為 {version}。從 {since} 起才會讀取模組的相依模組。", "ゲームは {version} です。必要なMODの指定は {since} 以降で読み込まれます。", "게임은 {version}입니다. 필요한 모드는 {since}부터 읽습니다.";
    sound_refused(name: &str, why: &str): "{name} was not added: {why}.", "未添加 {name}：{why}。", "未加入 {name}：{why}。", "{name} は追加されませんでした：{why}。", "{name}을(를) 추가하지 않았습니다: {why}.";
    model_added(name: &str): "{name} is added to the mod when you save.", "{name} 将在保存时添加到模组。", "{name} 將在儲存時加入模組。", "{name} は保存時にMODに追加されます。", "{name}이(가) 저장할 때 모드에 추가됩니다.";
    model_refused(name: &str, why: &str): "{name} can't be used: {why}", "无法使用 {name}：{why}", "無法使用 {name}：{why}", "{name} は使用できません: {why}", "{name}은(는) 사용할 수 없습니다: {why}";
    model_file_missing(name: &str): "{name}, which the model needs, is not beside it", "模型所需的 {name} 不在其旁边", "模型所需的 {name} 不在其旁邊", "モデルに必要な {name} が同じ場所にありません", "모델에 필요한 {name}이(가) 옆에 없습니다";
    model_file_outside(name: &str): "the model names {name}, which is outside its folder", "模型引用了文件夹之外的 {name}", "模型參照了資料夾之外的 {name}", "モデルがフォルダー外の {name} を参照しています", "모델이 폴더 밖의 {name}을(를) 참조합니다";
    sound_added(name: &str, seconds: f64): "{name} ({seconds:.1} s) is added to the mod when you save.", "{name}（{seconds:.1} 秒）将在保存时添加到模组。", "{name}（{seconds:.1} 秒）將在儲存時加入模組。", "{name}（{seconds:.1} 秒）は保存時にMODに追加されます。", "{name}({seconds:.1}초)이(가) 저장할 때 모드에 추가됩니다.";
    pilot_in(name: &str): "Pilot {name} is in the game.", "驾驶员 {name} 已加入游戏。", "駕駛員 {name} 已加入遊戲。", "パイロット {name} をゲームに入れました。", "파일럿 {name}이(가) 게임에 들어갔습니다.";
    pilot_out(name: &str): "Pilot {name} is out of the game.", "驾驶员 {name} 已从游戏中移出。", "駕駛員 {name} 已從遊戲中移出。", "パイロット {name} をゲームから外しました。", "파일럿 {name}이(가) 게임에서 빠졌습니다.";
    pilots_in(n: usize): "{n} pilots are in the game.", "{n} 名驾驶员已加入游戏。", "{n} 名駕駛員已加入遊戲。", "{n} 人のパイロットをゲームに入れました。", "파일럿 {n}명이 게임에 들어갔습니다.";
    pilots_out(n: usize): "{n} pilots are out of the game.", "{n} 名驾驶员已从游戏中移出。", "{n} 名駕駛員已從遊戲中移出。", "{n} 人のパイロットをゲームから外しました。", "파일럿 {n}명이 게임에서 빠졌습니다.";
    mod_not_deleted(name: &str, why: &str): "{name}: {why}. The mod was not deleted.", "{name}：{why}。模组未删除。", "{name}：{why}。模組未刪除。", "{name}：{why}。MODは削除していません。", "{name}: {why}. 모드를 삭제하지 않았습니다.";
    deleted_mods(n: usize, s: &str): "Deleted {n} mod{s}.", "已删除 {n} 个模组。", "已刪除 {n} 個模組。", "MODを {n} 件削除しました。", "모드 {n}개를 삭제했습니다.";
    deleted_pilots(n: usize, s: &str): "Deleted {n} pilot{s}.", "已删除 {n} 名驾驶员。", "已刪除 {n} 名駕駛員。", "パイロットを {n} 人削除しました。", "파일럿 {n}명을 삭제했습니다.";
    source_missing(id: &str): "{id}: source missing from the mods folder, its link was left as it is", "{id}：模组文件夹中缺少源文件，链接保持原样", "{id}：模組資料夾中缺少來源檔案，連結維持原狀", "{id}：MODフォルダーに元ファイルがないため、リンクはそのままにしました", "{id}: 모드 폴더에 원본이 없어 링크를 그대로 두었습니다";
    build_deployed(id: &str): "{id}: new build deployed", "{id}：已部署新构建", "{id}：已部署新建置", "{id}：新しいビルドを配置しました", "{id}: 새 빌드가 배포되었습니다";
    no_longer_there(what: &str): "{what} is no longer there", "{what} 已不存在", "{what} 已不存在", "{what} はもうありません", "{what}이(가) 더 이상 없습니다";
    explorer_failed(why: &str): "Could not open Explorer: {why}", "无法打开资源管理器：{why}", "無法開啟檔案總管：{why}", "エクスプローラーを開けませんでした：{why}", "탐색기를 열 수 없습니다: {why}";
    added_pilot(name: &str): "Added pilot {name}. Tick it to use it.", "已添加驾驶员 {name}。勾选后即可使用。", "已新增駕駛員 {name}。勾選後即可使用。", "パイロット {name} を追加しました。使うにはチェックを入れてください。", "파일럿 {name}을(를) 추가했습니다. 사용하려면 체크하세요.";
    added_mod(name: &str): "Added {name}. Tick it, press Launch, then tick it once in the game's MODS menu.", "已添加 {name}。勾选它并按“启动游戏”，然后在游戏的 MODS 菜单中勾选一次。", "已新增 {name}。勾選它並按「啟動遊戲」，然後在遊戲的 MODS 選單中勾選一次。", "{name} を追加しました。チェックして「ゲーム起動」を押し、ゲームの MODS メニューで一度チェックしてください。", "{name}을(를) 추가했습니다. 체크하고 '게임 실행'을 누른 다음 게임의 MODS 메뉴에서 한 번 체크하세요.";
    new_mod(id: &str): "New mod {id}. Tick it, press Launch, then tick it once in the game's MODS menu and restart the game.", "新模组 {id}。勾选它并按“启动游戏”，然后在游戏的 MODS 菜单中勾选一次并重启游戏。", "新模組 {id}。勾選它並按「啟動遊戲」，然後在遊戲的 MODS 選單中勾選一次並重新啟動遊戲。", "新しいMOD {id}。チェックして「ゲーム起動」を押し、ゲームの MODS メニューで一度チェックしてゲームを再起動してください。", "새 모드 {id}. 체크하고 '게임 실행'을 누른 다음 게임의 MODS 메뉴에서 한 번 체크하고 게임을 재시작하세요.";
    mods_folder_now(path: &dyn Display): "Mods folder is now {path}. The next deploy moves the links over.", "模组文件夹现为 {path}。下次部署时链接会一并迁移。", "模組資料夾現為 {path}。下次部署時連結會一併移轉。", "MODフォルダーを {path} にしました。次回の配置でリンクも移ります。", "모드 폴더가 이제 {path}입니다. 다음 배포 시 링크도 함께 이동합니다.";
    exe_not_there(exe: &str): "{exe} is not in that folder", "该文件夹中没有 {exe}", "該資料夾中沒有 {exe}", "そのフォルダーに {exe} がありません", "그 폴더에 {exe}이(가) 없습니다";
    not_a_glb(path: &dyn Display): "{path}: not a .glb", "{path}：不是 .glb 文件", "{path}：不是 .glb 檔案", "{path}：.glb ではありません", "{path}: .glb가 아닙니다";
    already_in_pilots(name: &str): "{name} is already in the pilots folder", "{name} 已在驾驶员文件夹中", "{name} 已在駕駛員資料夾中", "{name} はすでにパイロットフォルダーにあります", "{name}이(가) 이미 파일럿 폴더에 있습니다";
    many_models(name: &str): "{name} has more than one model in the pilots folder; keep one", "{name} 在驾驶员文件夹中有多个模型，请只保留一个", "{name} 在駕駛員資料夾中有多個模型，請只保留一個", "{name} のモデルがパイロットフォルダーに複数あります。1つだけ残してください", "{name}의 모델이 파일럿 폴더에 여러 개 있습니다. 하나만 남기세요";
    in_the_way(old: &dyn Display, new: &dyn Display): "{old} is in the way of {new}; remove one", "{old} 与 {new} 冲突，请删除其中一个", "{old} 與 {new} 衝突，請刪除其中一個", "{old} と {new} が重複しています。どちらかを削除してください", "{old}이(가) {new}와(과) 겹칩니다. 하나를 제거하세요";
    no_model_for(name: &str): "{name}: no model in the pilots folder", "{name}：驾驶员文件夹中没有模型", "{name}：駕駛員資料夾中沒有模型", "{name}：パイロットフォルダーにモデルがありません", "{name}: 파일럿 폴더에 모델이 없습니다";
    foreign_link(name: &str): "{name} is a link this manager did not make, so it was left alone", "{name} 是并非本管理器创建的链接，因此未做改动", "{name} 是並非本管理器建立的連結，因此未做變更", "{name} はこのマネージャーが作ったリンクではないため、そのままにしました", "{name}은(는) 이 매니저가 만들지 않은 링크라서 그대로 두었습니다";
    in_both(name: &str): "{name} is in both the game and the pilots folder; rename or remove one", "{name} 同时存在于游戏和驾驶员文件夹中，请重命名或删除其中一个", "{name} 同時存在於遊戲和駕駛員資料夾中，請重新命名或刪除其中一個", "{name} がゲームとパイロットフォルダーの両方にあります。どちらかの名前を変えるか削除してください", "{name}이(가) 게임과 파일럿 폴더 양쪽에 있습니다. 이름을 바꾸거나 하나를 제거하세요";
    same_id(extra: &dyn Display, kept: &dyn Display): "{extra}: same mod id as {kept}, which is used instead", "{extra}：与 {kept} 的模组 id 相同，改用后者", "{extra}：與 {kept} 的模組 id 相同，改用後者", "{extra}：{kept} と同じMOD idのため、そちらを使います", "{extra}: {kept}와(과) 모드 id가 같아 {kept}을(를) 대신 사용합니다";
    bad_mod_id(id: &str): "id \"{id}\" must use only lower case letters, digits, - and _", "id“{id}”只能使用小写字母、数字、- 和 _", "id「{id}」只能使用小寫字母、數字、- 和 _", "id「{id}」に使えるのは英小文字、数字、- と _ だけです", "id '{id}'에는 소문자, 숫자, - 및 _만 사용할 수 있습니다";
    active_profile_missing(name: &str): "the active profile \"{name}\" is not in the file", "当前配置档“{name}”不在文件中", "目前的設定檔「{name}」不在檔案中", "使用中のプロファイル「{name}」がファイルにありません", "활성 프로필 '{name}'이(가) 파일에 없습니다";
    sound_too_big(mb: f64, max: u64): "it is {mb:.1} MB, and the game takes up to {max} MB", "文件大小为 {mb:.1} MB，游戏最多支持 {max} MB", "檔案大小為 {mb:.1} MB，遊戲最多支援 {max} MB", "{mb:.1} MB あります。ゲームが扱えるのは {max} MB までです", "{mb:.1} MB이며, 게임은 최대 {max} MB까지 지원합니다";
    wrong_contents(extension: &str): "its contents are not {extension} audio", "文件内容不是 {extension} 音频", "檔案內容不是 {extension} 音訊", "中身が {extension} 音声ではありません", "내용이 {extension} 오디오가 아닙니다";
    cant_play(why: &str): "it can't be played: {why}", "无法播放：{why}", "無法播放：{why}", "再生できません：{why}", "재생할 수 없습니다: {why}";
    damaged_with(why: &dyn Display): "it is damaged ({why})", "文件已损坏（{why}）", "檔案已損毀（{why}）", "壊れています（{why}）", "손상되었습니다({why})";
    file_too_large(max: u64): "it is larger than {max} bytes", "文件超过 {max} 字节", "檔案超過 {max} 位元組", "{max} バイトを超えています", "{max}바이트를 초과합니다";

    replacement_added(path: &str, name: &str): "{path} replaced in {name}.", "已在 {name} 中替换 {path}。", "已在 {name} 中取代 {path}。", "{name} で {path} を差し替えました。", "{name}에서 {path}을(를) 교체했습니다.";
    replacement_wrong_ending(extension: &str): "pick a .{extension} file, like the game's", "请选择与游戏文件相同的 .{extension} 文件", "請選擇與遊戲檔案相同的 .{extension} 檔案", "ゲームと同じ .{extension} ファイルを選んでください", "게임 파일과 같은 .{extension} 파일을 선택하세요";
    replacement_too_big(mb: u64, max: u64): "it is {mb} MB, and the manager takes up to {max} MB", "文件大小为 {mb} MB，管理器最多接受 {max} MB", "檔案大小為 {mb} MB，管理器最多接受 {max} MB", "{mb} MB あります。マネージャーが扱えるのは {max} MB までです", "{mb} MB이며, 매니저는 최대 {max} MB까지 받습니다";
    not_that_picture(extension: &str): "its contents are not a {extension} picture", "文件内容不是 {extension} 图片", "檔案內容不是 {extension} 圖片", "中身が {extension} 画像ではありません", "내용이 {extension} 그림이 아닙니다";
    too_many_pixels(max: u32): "the picture is over {max} px on a side", "图片某一边超过 {max} 像素", "圖片某一邊超過 {max} 像素", "画像の一辺が {max} px を超えています", "그림의 한 변이 {max}px를 넘습니다";
    replacement_has_export(path: &str): "The mod has {path}.import, a Godot export, so the game would ignore a plain {path}.", "模组中有 Godot 导出的 {path}.import，游戏会忽略普通的 {path}。", "模組中有 Godot 匯出的 {path}.import，遊戲會忽略一般的 {path}。", "MODには Godot でエクスポートした {path}.import があるため、ゲームは通常の {path} を無視します。", "모드에 Godot에서 내보낸 {path}.import가 있어 게임이 일반 {path} 파일을 무시합니다.";
    replacement_old_game(version: &str, since: &str): "The game is {version}. It reads plain replacement files from {since}.", "当前游戏为 {version}。从 {since} 起才会读取普通的替换文件。", "目前遊戲為 {version}。從 {since} 起才會讀取一般的取代檔案。", "ゲームは {version} です。通常の差し替えファイルは {since} から読み込まれます。", "게임은 {version}입니다. 일반 교체 파일은 {since}부터 읽습니다.";

    mod_json_too_big(max_mb: u64): "mod.json is larger than {max_mb} MB", "mod.json 大于 {max_mb} MB", "mod.json 大於 {max_mb} MB", "mod.json が {max_mb} MB を超えています", "mod.json이(가) {max_mb} MB보다 큽니다";
    zip_too_many_entries(max: usize): "the zip has more than {max} entries", "zip 中的条目超过 {max} 个", "zip 中的項目超過 {max} 個", "zip のエントリが {max} 件を超えています", "zip 항목이 {max}개를 넘습니다";
    zip_entry_too_big(entry: &str, max_mb: u64): "{entry} is larger than {max_mb} MB", "{entry} 大于 {max_mb} MB", "{entry} 大於 {max_mb} MB", "{entry} が {max_mb} MB を超えています", "{entry}이(가) {max_mb} MB보다 큽니다";
    zip_not_a_file(entry: &str): "{entry} is not a regular file", "{entry} 不是普通文件", "{entry} 不是一般檔案", "{entry} は通常のファイルではありません", "{entry}은(는) 일반 파일이 아닙니다";

    // Errors. Their values arrive as text.
    err_json(path: String, why: String): "{path}: invalid JSON: {why}", "{path}：JSON 无效：{why}", "{path}：JSON 無效：{why}", "{path}：JSONが不正です：{why}", "{path}: 잘못된 JSON: {why}";
    err_zip_limit(path: String, why: String): "{path}: {why}", "{path}：{why}", "{path}：{why}", "{path}：{why}", "{path}: {why}";
    err_unsafe_path(path: String, name: String): "{path}: unsafe file name \"{name}\"", "{path}：不安全的文件名“{name}”", "{path}：不安全的名稱「{name}」", "{path}：安全でないファイル名 \"{name}\"", "{path}: 안전하지 않은 파일 이름 '{name}'";
    err_zip(path: String, why: String): "{path}: not a readable zip: {why}", "{path}：无法读取的 zip：{why}", "{path}：無法讀取的 zip：{why}", "{path}：読み込めないzipです：{why}", "{path}: 읽을 수 없는 zip: {why}";
    err_not_a_mod(path: String, why: String): "{path}: not a mod ({why})", "{path}：不是模组（{why}）", "{path}：不是模組（{why}）", "{path}：MODではありません（{why}）", "{path}: 모드가 아닙니다({why})";
    err_manifest(why: String): "invalid mod.json: {why}", "mod.json 无效：{why}", "mod.json 無效：{why}", "mod.json が不正です：{why}", "잘못된 mod.json: {why}";
    err_future_version(file: String, found: String, supported: String): "{file} was written by a newer version of this tool (file version {found}, this tool understands up to {supported})", "{file} 由更新版本的本工具写入（文件版本 {found}，本工具最高支持 {supported}）", "{file} 由較新版本的本工具寫入（檔案版本 {found}，本工具最高支援 {supported}）", "{file} は新しいバージョンのこのツールで作成されています（ファイル版 {found}、対応は {supported} まで）", "{file}은(는) 이 도구의 최신 버전에서 작성되었습니다(파일 버전 {found}, 이 도구는 {supported}까지 지원)";
    err_bad_version(file: String): "{file}: missing or invalid \"version\" field", "{file}：缺少或无效的 \"version\" 字段", "{file}：缺少或無效的 \"version\" 欄位", "{file}：\"version\" フィールドがないか不正です", "{file}: \"version\" 필드가 없거나 잘못되었습니다";
    err_already_stored(id: String): "a mod with id \"{id}\" is already in the store", "模组库中已有 id 为“{id}”的模组", "模組庫中已有 id 為「{id}」的模組", "id「{id}」のMODはすでにあります", "id '{id}'인 모드가 이미 저장소에 있습니다";
    err_not_ours(path: String): "{path} is not ours (it does not match the store), so it was left alone", "{path} 不是本管理器的内容（与模组库不符），因此未做改动", "{path} 不是本管理器的內容（與模組庫不符），因此未做變更", "{path} は管理対象外（保管内容と一致しない）のため、そのままにしました", "{path}은(는) 이 매니저의 것이 아니어서(저장소와 일치하지 않음) 그대로 두었습니다";
    err_link(kind: String, why: String): "link {kind} is not valid for this mod: {why}", "此模组无法使用 {kind} 链接：{why}", "此模組無法使用 {kind} 連結：{why}", "このMODには {kind} リンクを使えません：{why}", "이 모드에는 {kind} 링크를 사용할 수 없습니다: {why}";
    err_watch(path: String, why: String): "{path}: cannot watch for changes: {why}", "{path}：无法监视变更：{why}", "{path}：無法監看變更：{why}", "{path}：変更を監視できません：{why}", "{path}: 변경 사항을 감시할 수 없습니다: {why}";
    err_changed_on_disk(path: String, file: String): "{path}: {file} changed since it was opened, so it was not saved", "{path}：{file} 在打开后已被更改，因此未保存", "{path}：{file} 在開啟後已被變更，因此未儲存", "{path}：{file} は開いた後に変更されたため、保存していません", "{path}: {file}이(가) 열린 뒤 변경되어 저장하지 않았습니다";
    err_too_large(path: String, max: String): "{path}: larger than {max} bytes", "{path}：超过 {max} 字节", "{path}：超過 {max} 位元組", "{path}：{max} バイトを超えています", "{path}: {max}바이트를 초과합니다";

    // Contact sheets.
    sheet_views_subtitle(n: usize): "{n} views around the model (360°)", "{n} 个环绕模型的视角（360°）", "{n} 個環繞模型的視角（360°）", "モデルを一周する {n} 視点（360°）", "모델 주위 {n}개 시점(360°)";
    sheet_status_rendering(done: usize, total: usize): "Rendering view {done}/{total}", "正在渲染视图 {done}/{total}", "正在渲染檢視 {done}/{total}", "ビューを描画中 {done}/{total}", "시점 {done}/{total} 렌더링 중";
    sheet_exported(path: &dyn Display): "Contact sheet saved to {path}.", "联系表已保存到 {path}。", "聯絡表已儲存到 {path}。", "コンタクトシートを {path} に保存しました。", "콘택트 시트를 {path}에 저장했습니다.";
    sheet_export_failed(why: &dyn Display): "The contact sheet could not be saved: {why}", "无法保存联系表：{why}", "無法儲存聯絡表：{why}", "コンタクトシートを保存できません：{why}", "콘택트 시트를 저장할 수 없습니다: {why}";
    sheet_export_name(pilot: &str): "{pilot} contact sheet.jpg", "{pilot} 联系表.jpg", "{pilot} 聯絡表.jpg", "{pilot} コンタクトシート.jpg", "{pilot} 콘택트 시트.jpg";
    sheet_preview_failed(why: String): "The finished sheet could not be shown: {why}", "无法显示已完成的联系表：{why}", "無法顯示已完成的聯絡表：{why}", "完成したシートを表示できません：{why}", "완성된 시트를 표시할 수 없습니다: {why}";
    standard_value(value: &str): "standard {value}", "标准：{value}", "標準：{value}", "標準：{value}", "표준: {value}";
    machine_range(min: f64, max: f64): "{min} to {max}. The game uses the nearest value in range.", "范围 {min} 到 {max}。超出时游戏使用最接近的值。", "範圍 {min} 到 {max}。超出時遊戲使用最接近的值。", "範囲 {min}～{max}。範囲外は最も近い値になります。", "{min}에서 {max}까지. 범위를 벗어나면 가장 가까운 값을 사용합니다.";
    fcs_missing(name: &str): "No file has a profile named {name}, so the game uses standard.", "没有文件包含名为 {name} 的配置，游戏将使用 standard。", "沒有檔案包含名為 {name} 的設定檔，遊戲將使用 standard。", "{name} というプロファイルはどのファイルにもないため、ゲームは standard を使います。", "{name} 프로필이 있는 파일이 없어 게임은 standard를 씁니다.";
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
