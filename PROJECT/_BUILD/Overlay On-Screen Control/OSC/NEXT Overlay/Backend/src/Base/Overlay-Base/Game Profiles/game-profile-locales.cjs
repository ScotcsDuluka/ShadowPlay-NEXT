'use strict';
// Standalone namespaced dictionary, synchronized with the Launcher’s established 28 locale labels.
// Original native overlay translation files remain untouched.
const base={
  "en_US": {
    "preference": "Windows GPU preference",
    "running": "Running programs",
    "selectProgram": "Select a program",
    "restart": "Restart the program if needed to use the selected GPU.",
    "partial": "Profile saved; GPU preference could not be confirmed.",
    "notifyFailed": "Change saved; notification was not delivered.",
    "confirmRemove": "Remove the selected program and its Windows GPU preference?",
    "loading": "Loading…",
    "title": "Game Profile",
    "refresh": "Refresh",
    "browse": "Add a program",
    "add": "Add",
    "apply": "APPLY",
    "systemDefault": "Default",
    "noRunning": "No new programs found",
    "failed": "There was a problem. Try again later.",
    "unavailable": "Not available"
  },
  "en_GB": {
    "preference": "Windows GPU preference",
    "running": "Running programs",
    "selectProgram": "Select a program",
    "restart": "Restart the program if needed to use the selected GPU.",
    "partial": "Profile saved; GPU preference could not be confirmed.",
    "notifyFailed": "Change saved; notification was not delivered.",
    "confirmRemove": "Remove the selected program and its Windows GPU preference?",
    "loading": "Loading…",
    "title": "Game Profile",
    "refresh": "Refresh",
    "browse": "Add a program",
    "add": "Add",
    "apply": "APPLY",
    "systemDefault": "Default",
    "noRunning": "No new programs found",
    "failed": "There was a problem. Try again later.",
    "unavailable": "Not available"
  },
  "cs_CZ": {
    "preference": "Předvolba GPU ve Windows",
    "running": "Spuštěné programy",
    "selectProgram": "Vyberte program",
    "restart": "V případě potřeby program restartujte, aby používal vybranou GPU.",
    "partial": "Profil byl uložen; předvolbu GPU nelze potvrdit.",
    "notifyFailed": "Změna byla uložena; oznámení nebylo doručeno.",
    "confirmRemove": "Odebrat vybraný program a jeho předvolbu GPU ve Windows?",
    "loading": "Načítání…",
    "title": "Herní profil",
    "refresh": "Obnovit",
    "browse": "Přidat program",
    "add": "Přidat",
    "apply": "POUŽÍT",
    "systemDefault": "Výchozí",
    "noRunning": "Nenalezeny žádné nové programy",
    "failed": "Došlo k problému. Zkuste to znovu později.",
    "unavailable": "Není k dispozici"
  },
  "da_DK": {
    "preference": "Windows GPU-indstilling",
    "running": "Kørende programmer",
    "selectProgram": "Vælg et program",
    "restart": "Genstart om nødvendigt programmet for at bruge den valgte GPU.",
    "partial": "Profilen er gemt; GPU-indstillingen kunne ikke bekræftes.",
    "notifyFailed": "Ændringen er gemt; meddelelsen blev ikke leveret.",
    "confirmRemove": "Fjern det valgte program og dets Windows GPU-indstilling?",
    "loading": "Indlæser…",
    "title": "Spilprofil",
    "refresh": "Opdater",
    "browse": "Tilføj et program",
    "add": "Tilføj",
    "apply": "ANVEND",
    "systemDefault": "Standard",
    "noRunning": "Der blev ikke fundet nogen nye programmer",
    "failed": "Der opstod et problem. Prøv igen senere.",
    "unavailable": "Ikke tilgængelig"
  },
  "de_DE": {
    "preference": "Windows-GPU-Einstellung",
    "running": "Laufende Programme",
    "selectProgram": "Programm auswählen",
    "restart": "Starten Sie das Programm bei Bedarf neu, um die ausgewählte GPU zu verwenden.",
    "partial": "Profil gespeichert; GPU-Einstellung konnte nicht bestätigt werden.",
    "notifyFailed": "Änderung gespeichert; Benachrichtigung nicht zugestellt.",
    "confirmRemove": "Ausgewähltes Programm und dessen Windows-GPU-Einstellung entfernen?",
    "loading": "Wird geladen…",
    "title": "Spielprofil",
    "refresh": "Aktualisieren",
    "browse": "Programm hinzufügen",
    "add": "Hinzufügen",
    "apply": "ÜBERNEHMEN",
    "systemDefault": "Standard",
    "noRunning": "Keine neuen Programme gefunden",
    "failed": "Es ist ein Problem aufgetreten. Bitte versuchen Sie es später erneut.",
    "unavailable": "Nicht verfügbar"
  },
  "el_GR": {
    "preference": "Προτίμηση GPU των Windows",
    "running": "Προγράμματα που εκτελούνται",
    "selectProgram": "Επιλέξτε πρόγραμμα",
    "restart": "Επανεκκινήστε το πρόγραμμα, εάν χρειάζεται, για χρήση της επιλεγμένης GPU.",
    "partial": "Το προφίλ αποθηκεύτηκε· η προτίμηση GPU δεν επιβεβαιώθηκε.",
    "notifyFailed": "Η αλλαγή αποθηκεύτηκε· η ειδοποίηση δεν παραδόθηκε.",
    "confirmRemove": "Να αφαιρεθεί το πρόγραμμα και η προτίμηση GPU των Windows;",
    "loading": "Φόρτωση…",
    "title": "Προφίλ παιχνιδιού",
    "refresh": "Ανανέωση",
    "browse": "Προσθήκη προγράμματος",
    "add": "Προσθήκη",
    "apply": "ΕΦΑΡΜΟΓΗ",
    "systemDefault": "Προεπιλογή",
    "noRunning": "Δεν βρέθηκαν νέα προγράμματα",
    "failed": "Υπήρξε πρόβλημα. Δοκιμάστε ξανά αργότερα.",
    "unavailable": "Δεν διατίθεται"
  },
  "es_ES": {
    "preference": "Preferencia de GPU de Windows",
    "running": "Programas en ejecución",
    "selectProgram": "Selecciona un programa",
    "restart": "Reinicia el programa si es necesario para usar la GPU seleccionada.",
    "partial": "Perfil guardado; no se pudo confirmar la preferencia de GPU.",
    "notifyFailed": "Cambio guardado; no se entregó la notificación.",
    "confirmRemove": "¿Eliminar el programa seleccionado y su preferencia de GPU de Windows?",
    "loading": "Cargando…",
    "title": "Perfil de juego",
    "refresh": "Actualizar",
    "browse": "Agregar un programa",
    "add": "Agregar",
    "apply": "APLICAR",
    "systemDefault": "Predeterminado",
    "noRunning": "No se han encontrado programas nuevos",
    "failed": "Se ha producido un problema. Inténtelo de nuevo más tarde.",
    "unavailable": "No disponible"
  },
  "es_MX": {
    "preference": "Preferencia de GPU de Windows",
    "running": "Programas en ejecución",
    "selectProgram": "Selecciona un programa",
    "restart": "Reinicia el programa si es necesario para usar la GPU seleccionada.",
    "partial": "Perfil guardado; no se pudo confirmar la preferencia de GPU.",
    "notifyFailed": "Cambio guardado; no se entregó la notificación.",
    "confirmRemove": "¿Eliminar el programa seleccionado y su preferencia de GPU de Windows?",
    "loading": "Cargando…",
    "title": "Perfil de juego",
    "refresh": "Actualizar",
    "browse": "Agregar un programa",
    "add": "Agregar",
    "apply": "APLICAR",
    "systemDefault": "Valor predeterminado",
    "noRunning": "No se encontraron nuevos programas",
    "failed": "Hubo un problema. Inténtelo de nuevo más tarde.",
    "unavailable": "No disponible"
  },
  "fi_FI": {
    "preference": "Windowsin GPU-asetus",
    "running": "Käynnissä olevat ohjelmat",
    "selectProgram": "Valitse ohjelma",
    "restart": "Käynnistä ohjelma tarvittaessa uudelleen valitun GPU:n käyttämiseksi.",
    "partial": "Profiili tallennettu; GPU-asetusta ei voitu vahvistaa.",
    "notifyFailed": "Muutos tallennettu; ilmoitusta ei toimitettu.",
    "confirmRemove": "Poistetaanko valittu ohjelma ja sen Windowsin GPU-asetus?",
    "loading": "Ladataan…",
    "title": "Peliprofiili",
    "refresh": "Virkistä",
    "browse": "Lisää ohjelma",
    "add": "Lisää",
    "apply": "KÄYTÄ",
    "systemDefault": "Oletus",
    "noRunning": "Uusia ohjelmia ei löytynyt",
    "failed": "Ilmeni ongelma. Yritä myöhemmin uudelleen.",
    "unavailable": "Ei saatavilla"
  },
  "fr_FR": {
    "preference": "Préférence GPU de Windows",
    "running": "Programmes en cours",
    "selectProgram": "Sélectionner un programme",
    "restart": "Redémarrez le programme si nécessaire pour utiliser le GPU sélectionné.",
    "partial": "Profil enregistré ; préférence GPU non confirmée.",
    "notifyFailed": "Modification enregistrée ; notification non transmise.",
    "confirmRemove": "Supprimer le programme sélectionné et sa préférence GPU de Windows ?",
    "loading": "Chargement…",
    "title": "Profil de jeu",
    "refresh": "Actualiser",
    "browse": "Ajouter un programme",
    "add": "Ajouter",
    "apply": "APPLIQUER",
    "systemDefault": "Par défaut",
    "noRunning": "Aucun nouveau programme n’a été trouvé",
    "failed": "Un problème est survenu. Réessayez plus tard.",
    "unavailable": "Non disponible"
  },
  "hu_HU": {
    "preference": "Windows GPU-beállítás",
    "running": "Futó programok",
    "selectProgram": "Válasszon programot",
    "restart": "Szükség esetén indítsa újra a programot a kiválasztott GPU használatához.",
    "partial": "Profil mentve; a GPU-beállítás nem ellenőrizhető.",
    "notifyFailed": "Módosítás mentve; az értesítés kézbesítése sikertelen.",
    "confirmRemove": "Eltávolítja a kiválasztott programot és Windows GPU-beállítását?",
    "loading": "Betöltés…",
    "title": "Játékprofil",
    "refresh": "Frissítés",
    "browse": "Program hozzáadása",
    "add": "Hozzáadás",
    "apply": "ALKALMAZ",
    "systemDefault": "Alapértelmezett",
    "noRunning": "Nem találhatók új programok",
    "failed": "Probléma történt. Próbálja meg később.",
    "unavailable": "Nem áll rendelkezésre"
  },
  "it_IT": {
    "preference": "Preferenza GPU di Windows",
    "running": "Programmi in esecuzione",
    "selectProgram": "Seleziona un programma",
    "restart": "Se necessario, riavvia il programma per usare la GPU selezionata.",
    "partial": "Profilo salvato; impossibile confermare la preferenza GPU.",
    "notifyFailed": "Modifica salvata; notifica non recapitata.",
    "confirmRemove": "Rimuovere il programma selezionato e la sua preferenza GPU di Windows?",
    "loading": "Caricamento…",
    "title": "Profilo di gioco",
    "refresh": "Aggiorna",
    "browse": "Aggiungi programma",
    "add": "Aggiungi",
    "apply": "APPLICA",
    "systemDefault": "Predefinito",
    "noRunning": "Non sono stati trovati nuovi programmi",
    "failed": "Si è verificato un problema. Riprova più tardi.",
    "unavailable": "Non disponibile"
  },
  "ja_JP": {
    "preference": "Windows の GPU 設定",
    "running": "実行中のプログラム",
    "selectProgram": "プログラムを選択",
    "restart": "必要に応じてプログラムを再起動すると、選択した GPU が使用されます。",
    "partial": "プロファイルは保存されましたが、GPU 設定を確認できませんでした。",
    "notifyFailed": "変更は保存されましたが、通知は送信されませんでした。",
    "confirmRemove": "選択したプログラムと Windows の GPU 設定を削除しますか？",
    "loading": "読み込み中…",
    "title": "ゲームプロファイル",
    "refresh": "リフレッシュ",
    "browse": "プログラムの追加",
    "add": "追加",
    "apply": "適用",
    "systemDefault": "デフォルト",
    "noRunning": "新しいプログラムが見つかりません",
    "failed": "問題が発生しました。後でもう一度試してください。",
    "unavailable": "使用できません"
  },
  "ko_KR": {
    "preference": "Windows GPU 기본 설정",
    "running": "실행 중인 프로그램",
    "selectProgram": "프로그램 선택",
    "restart": "선택한 GPU를 사용하려면 필요한 경우 프로그램을 다시 시작하세요.",
    "partial": "프로필을 저장했지만 GPU 기본 설정을 확인하지 못했습니다.",
    "notifyFailed": "변경 사항을 저장했지만 알림이 전달되지 않았습니다.",
    "confirmRemove": "선택한 프로그램과 Windows GPU 기본 설정을 제거하시겠습니까?",
    "loading": "로드 중…",
    "title": "게임 프로필",
    "refresh": "새로 고침",
    "browse": "프로그램 추가",
    "add": "추가",
    "apply": "적용",
    "systemDefault": "기본값",
    "noRunning": "신규 프로그램 찾을 수 없음",
    "failed": "문제가 있습니다. 나중에 다시 시도하십시오.",
    "unavailable": "사용 불가능함"
  },
  "nl_NL": {
    "preference": "Windows-GPU-voorkeur",
    "running": "Actieve programma’s",
    "selectProgram": "Selecteer een programma",
    "restart": "Start het programma zo nodig opnieuw om de gekozen GPU te gebruiken.",
    "partial": "Profiel opgeslagen; GPU-voorkeur kon niet worden bevestigd.",
    "notifyFailed": "Wijziging opgeslagen; melding niet afgeleverd.",
    "confirmRemove": "Geselecteerd programma en zijn Windows-GPU-voorkeur verwijderen?",
    "loading": "Laden…",
    "title": "Gameprofiel",
    "refresh": "Vernieuwen",
    "browse": "Programma toevoegen",
    "add": "Toevoegen",
    "apply": "TOEPASSEN",
    "systemDefault": "Standaard",
    "noRunning": "Geen nieuwe programma's gevonden",
    "failed": "Er was een probleem. Probeer het later opnieuw.",
    "unavailable": "Niet beschikbaar"
  },
  "nb_NO": {
    "preference": "Windows GPU-innstilling",
    "running": "Programmer som kjører",
    "selectProgram": "Velg et program",
    "restart": "Start programmet på nytt om nødvendig for å bruke valgt GPU.",
    "partial": "Profilen er lagret; GPU-innstillingen kunne ikke bekreftes.",
    "notifyFailed": "Endringen er lagret; varselet ble ikke levert.",
    "confirmRemove": "Fjerne valgt program og Windows GPU-innstillingen?",
    "loading": "Laster inn…",
    "title": "Spillprofil",
    "refresh": "Oppdater",
    "browse": "Legg til et program",
    "add": "Legg til",
    "apply": "BRUK",
    "systemDefault": "Standard",
    "noRunning": "Ingen nye programmer ble funnet",
    "failed": "Det oppstod et problem. Prøv igjen senere.",
    "unavailable": "Ikke tilgjengelig"
  },
  "pl_PL": {
    "preference": "Preferencja GPU systemu Windows",
    "running": "Uruchomione programy",
    "selectProgram": "Wybierz program",
    "restart": "W razie potrzeby uruchom program ponownie, aby użyć wybranego GPU.",
    "partial": "Zapisano profil; nie udało się potwierdzić preferencji GPU.",
    "notifyFailed": "Zapisano zmianę; nie dostarczono powiadomienia.",
    "confirmRemove": "Usunąć wybrany program i jego preferencję GPU systemu Windows?",
    "loading": "Wczytywanie…",
    "title": "Profil gry",
    "refresh": "Odśwież",
    "browse": "Dodaj program",
    "add": "Dodaj",
    "apply": "ZASTOSUJ",
    "systemDefault": "Domyślne",
    "noRunning": "Nie znaleziono nowych programów",
    "failed": "Wystąpił problem. Spróbuj ponownie później.",
    "unavailable": "Niedostępne"
  },
  "pt_PT": {
    "preference": "Preferência de GPU do Windows",
    "running": "Programas em execução",
    "selectProgram": "Selecionar um programa",
    "restart": "Reinicie o programa, se necessário, para utilizar a GPU selecionada.",
    "partial": "Perfil guardado; não foi possível confirmar a preferência de GPU.",
    "notifyFailed": "Alteração guardada; notificação não entregue.",
    "confirmRemove": "Remover o programa selecionado e a respetiva preferência de GPU do Windows?",
    "loading": "A carregar…",
    "title": "Perfil de jogo",
    "refresh": "Atualizar",
    "browse": "Adicionar um programa",
    "add": "Adicionar",
    "apply": "APLICAR",
    "systemDefault": "Predefinição",
    "noRunning": "Nenhum programa novo encontrado",
    "failed": "Ocorreu um problema. Tente novamente mais tarde.",
    "unavailable": "Não disponível"
  },
  "pt_BR": {
    "preference": "Preferência de GPU do Windows",
    "running": "Programas em execução",
    "selectProgram": "Selecionar um programa",
    "restart": "Reinicie o programa, se necessário, para usar a GPU selecionada.",
    "partial": "Perfil salvo; não foi possível confirmar a preferência de GPU.",
    "notifyFailed": "Alteração salva; notificação não entregue.",
    "confirmRemove": "Remover o programa selecionado e sua preferência de GPU do Windows?",
    "loading": "Carregando…",
    "title": "Perfil de jogo",
    "refresh": "Atualizar",
    "browse": "Adicionar um programa",
    "add": "Adicionar",
    "apply": "APLICAR",
    "systemDefault": "Padrão",
    "noRunning": "Nenhum novo programa encontrado",
    "failed": "Houve um problema. Tente novamente mais tarde.",
    "unavailable": "Não disponível"
  },
  "ru_RU": {
    "preference": "Предпочтение GPU в Windows",
    "running": "Запущенные программы",
    "selectProgram": "Выберите программу",
    "restart": "При необходимости перезапустите программу, чтобы использовать выбранный GPU.",
    "partial": "Профиль сохранён; настройку GPU не удалось подтвердить.",
    "notifyFailed": "Изменение сохранено; уведомление не доставлено.",
    "confirmRemove": "Удалить программу и её настройку GPU в Windows?",
    "loading": "Загрузка…",
    "title": "Профиль игры",
    "refresh": "Обновить",
    "browse": "Добавить программу",
    "add": "Добавить",
    "apply": "ПРИМЕНИТЬ",
    "systemDefault": "По умолчанию",
    "noRunning": "Новые программы не найдены",
    "failed": "Возникла проблема. Повторите попытку позже.",
    "unavailable": "Недоступно"
  },
  "sk_SK": {
    "preference": "Predvoľba GPU v systéme Windows",
    "running": "Spustené programy",
    "selectProgram": "Vyberte program",
    "restart": "V prípade potreby reštartujte program, aby používal vybraný GPU.",
    "partial": "Profil bol uložený; predvoľbu GPU sa nepodarilo potvrdiť.",
    "notifyFailed": "Zmena bola uložená; oznámenie nebolo doručené.",
    "confirmRemove": "Odstrániť vybraný program a jeho predvoľbu GPU v systéme Windows?",
    "loading": "Načítava sa…",
    "title": "Herný profil",
    "refresh": "Obnoviť",
    "browse": "Pridať program",
    "add": "Pridať",
    "apply": "POUŽIŤ",
    "systemDefault": "Predvolené",
    "noRunning": "Nenašli sa žiadne nové programy",
    "failed": "Vyskytol sa problém. Skúste to znova neskôr.",
    "unavailable": "Nie je k dispozícii"
  },
  "sl_SI": {
    "preference": "Nastavitev GPU v sistemu Windows",
    "running": "Programi, ki se izvajajo",
    "selectProgram": "Izberite program",
    "restart": "Po potrebi znova zaženite program, da uporabi izbrani GPU.",
    "partial": "Profil je shranjen; nastavitve GPU ni bilo mogoče potrditi.",
    "notifyFailed": "Sprememba je shranjena; obvestilo ni bilo dostavljeno.",
    "confirmRemove": "Odstranim izbrani program in njegovo nastavitev GPU v sistemu Windows?",
    "loading": "Nalaganje…",
    "title": "Profil igre",
    "refresh": "Osveži",
    "browse": "Dodaj program",
    "add": "Dodaj",
    "apply": "UPORABI",
    "systemDefault": "Privzeto",
    "noRunning": "Nobeni novi programi niso bili najdeni",
    "failed": "Prišlo je do težave. Poskusite še enkrat kasneje.",
    "unavailable": "Ni na voljo"
  },
  "sv_SE": {
    "preference": "Windows GPU-inställning",
    "running": "Program som körs",
    "selectProgram": "Välj ett program",
    "restart": "Starta om programmet vid behov för att använda vald GPU.",
    "partial": "Profilen har sparats; GPU-inställningen kunde inte bekräftas.",
    "notifyFailed": "Ändringen har sparats; meddelandet levererades inte.",
    "confirmRemove": "Ta bort valt program och dess Windows GPU-inställning?",
    "loading": "Läser in…",
    "title": "Spelprofil",
    "refresh": "Uppdatera",
    "browse": "Lägg till ett program",
    "add": "Lägg till",
    "apply": "TILLÄMPA",
    "systemDefault": "Standard",
    "noRunning": "Inga nya appar hittades",
    "failed": "Det uppstod ett problem. Försök igen senare.",
    "unavailable": "Ej tillgänglig"
  },
  "th_TH": {
    "preference": "การตั้งค่า GPU ของ Windows",
    "running": "โปรแกรมที่กำลังทำงาน",
    "selectProgram": "เลือกโปรแกรม",
    "restart": "เริ่มโปรแกรมใหม่หากจำเป็นเพื่อใช้ GPU ที่เลือก",
    "partial": "บันทึกโปรไฟล์แล้ว แต่ยังยืนยันการตั้งค่า GPU ไม่ได้",
    "notifyFailed": "บันทึกการเปลี่ยนแปลงแล้ว แต่ส่งการแจ้งเตือนไม่สำเร็จ",
    "confirmRemove": "ลบโปรแกรมที่เลือกและการตั้งค่า GPU ของ Windows สำหรับโปรแกรมนี้หรือไม่",
    "loading": "กำลังโหลด…",
    "title": "โปรไฟล์เกม",
    "refresh": "รีเฟรช",
    "browse": "เพิ่มโปรแกรม",
    "add": "เพิ่ม",
    "apply": "นําไปใช้",
    "systemDefault": "ค่าเริ่มต้น",
    "noRunning": "ไม่พบโปรแกรมใหม่",
    "failed": "มีปัญหา ลองอีกครั้งในภายหลัง",
    "unavailable": "ไม่พร้อมใช้งาน"
  },
  "tr_TR": {
    "preference": "Windows GPU tercihi",
    "running": "Çalışan programlar",
    "selectProgram": "Bir program seçin",
    "restart": "Seçilen GPU’yu kullanmak için gerekirse programı yeniden başlatın.",
    "partial": "Profil kaydedildi; GPU tercihi doğrulanamadı.",
    "notifyFailed": "Değişiklik kaydedildi; bildirim iletilemedi.",
    "confirmRemove": "Seçilen programı ve Windows GPU tercihini kaldırmak istiyor musunuz?",
    "loading": "Yükleniyor…",
    "title": "Oyun profili",
    "refresh": "Yenile",
    "browse": "Program Ekle",
    "add": "Ekle",
    "apply": "UYGULA",
    "systemDefault": "Varsayılan",
    "noRunning": "Yeni program bulunamadı",
    "failed": "Bir sorun oluştu. Daha sonra tekrar deneyin.",
    "unavailable": "Yok"
  },
  "uk_UA": {
    "preference": "Налаштування GPU у Windows",
    "running": "Запущені програми",
    "selectProgram": "Виберіть програму",
    "restart": "За потреби перезапустіть програму, щоб використовувати вибраний GPU.",
    "partial": "Профіль збережено; налаштування GPU не підтверджено.",
    "notifyFailed": "Зміну збережено; сповіщення не доставлено.",
    "confirmRemove": "Видалити вибрану програму та її налаштування GPU у Windows?",
    "loading": "Завантаження…",
    "title": "Профіль гри",
    "refresh": "Оновити",
    "browse": "Додати програму",
    "add": "Додати",
    "apply": "ЗАСТОСУВАТИ",
    "systemDefault": "За замовчуванням",
    "noRunning": "Не знайдено жодної нової програми",
    "failed": "Виникла проблема. Повторіть спробу пізніше.",
    "unavailable": "Недоступно"
  },
  "zh_CN": {
    "preference": "Windows GPU 首选项",
    "running": "正在运行的程序",
    "selectProgram": "选择程序",
    "restart": "如有必要，请重新启动程序以使用所选 GPU。",
    "partial": "配置文件已保存，但无法确认 GPU 首选项。",
    "notifyFailed": "更改已保存，但通知未送达。",
    "confirmRemove": "是否移除所选程序及其 Windows GPU 首选项？",
    "loading": "正在加载…",
    "title": "游戏配置文件",
    "refresh": "刷新",
    "browse": "添加程序",
    "add": "添加",
    "apply": "应用",
    "systemDefault": "默认",
    "noRunning": "未找到新的程序",
    "failed": "出现问题。请稍后再试。",
    "unavailable": "不可用"
  },
  "zh_TW": {
    "preference": "Windows GPU 偏好設定",
    "running": "執行中的程式",
    "selectProgram": "選擇程式",
    "restart": "如有需要，請重新啟動程式以使用選取的 GPU。",
    "partial": "已儲存設定檔，但無法確認 GPU 偏好設定。",
    "notifyFailed": "已儲存變更，但未送達通知。",
    "confirmRemove": "是否移除選取的程式及其 Windows GPU 偏好設定？",
    "loading": "載入中…",
    "title": "遊戲設定檔",
    "refresh": "重新整理",
    "browse": "新增程式",
    "add": "新增",
    "apply": "套用",
    "systemDefault": "預設值",
    "noRunning": "找不到新程式",
    "failed": "發生問題。請稍後再試。",
    "unavailable": "不可用"
  }
};
const keys=['noProfiles','added','cancelled','chooseGpu','saved','applied','reset','removed','timeout','refreshFailed','notConfigured','configured','runtimeUnverified','runtimeVerified'];
const extra={
en_US:['No game profiles yet. Add a program.','Game added. Choose a GPU.','Executable selection cancelled.','Choose a GPU, then save or apply.','Profile saved. Windows GPU preference unchanged.','Windows GPU preference applied and verified. Restart the program if needed.','Windows GPU preference reset to default.','Game profile removed.','Request timed out. Try again.','Could not refresh game profiles.','Not configured','Profile configured','GPU not yet verified while running','GPU verified while running'],
cs_CZ:['Zatím žádné herní profily. Přidejte program.','Hra přidána. Vyberte GPU.','Výběr spustitelného souboru byl zrušen.','Vyberte GPU a uložte nebo použijte nastavení.','Profil uložen. Předvolba GPU ve Windows se nezměnila.','Předvolba GPU ve Windows byla použita a ověřena. V případě potřeby program restartujte.','Předvolba GPU ve Windows byla obnovena na výchozí.','Herní profil odebrán.','Vypršel časový limit požadavku. Zkuste to znovu.','Herní profily nelze aktualizovat.','Nenastaveno','Profil nastaven','GPU za běhu dosud neověřena','GPU za běhu ověřena'],
da_DK:['Ingen spilprofiler endnu. Tilføj et program.','Spillet er tilføjet. Vælg en GPU.','Valg af programfil annulleret.','Vælg en GPU, og gem eller anvend.','Profilen er gemt. Windows GPU-indstillingen er uændret.','Windows GPU-indstillingen er anvendt og bekræftet. Genstart om nødvendigt programmet.','Windows GPU-indstillingen er nulstillet til standard.','Spilprofil fjernet.','Anmodningen fik timeout. Prøv igen.','Spilprofilerne kunne ikke opdateres.','Ikke konfigureret','Profil konfigureret','GPU endnu ikke verificeret under kørsel','GPU verificeret under kørsel'],
de_DE:['Noch keine Spielprofile. Fügen Sie ein Programm hinzu.','Spiel hinzugefügt. Wählen Sie eine GPU aus.','Auswahl der ausführbaren Datei abgebrochen.','Wählen Sie eine GPU aus und speichern oder übernehmen Sie die Einstellung.','Profil gespeichert. Windows-GPU-Einstellung unverändert.','Windows-GPU-Einstellung übernommen und überprüft. Starten Sie das Programm bei Bedarf neu.','Windows-GPU-Einstellung auf Standard zurückgesetzt.','Spielprofil entfernt.','Zeitüberschreitung bei der Anfrage. Versuchen Sie es erneut.','Spielprofile konnten nicht aktualisiert werden.','Nicht konfiguriert','Profil konfiguriert','GPU zur Laufzeit noch nicht verifiziert','GPU zur Laufzeit verifiziert'],
el_GR:['Δεν υπάρχουν ακόμη προφίλ παιχνιδιών. Προσθέστε πρόγραμμα.','Το παιχνίδι προστέθηκε. Επιλέξτε GPU.','Η επιλογή εκτελέσιμου αρχείου ακυρώθηκε.','Επιλέξτε GPU και αποθηκεύστε ή εφαρμόστε τη ρύθμιση.','Το προφίλ αποθηκεύτηκε. Η προτίμηση GPU των Windows δεν άλλαξε.','Η προτίμηση GPU των Windows εφαρμόστηκε και επαληθεύτηκε. Επανεκκινήστε το πρόγραμμα αν χρειάζεται.','Η προτίμηση GPU των Windows επανήλθε στην προεπιλογή.','Το προφίλ παιχνιδιού αφαιρέθηκε.','Το αίτημα έληξε. Δοκιμάστε ξανά.','Δεν ήταν δυνατή η ανανέωση των προφίλ παιχνιδιών.','Δεν έχει ρυθμιστεί','Το προφίλ έχει ρυθμιστεί','Η GPU δεν έχει ακόμη επαληθευτεί κατά την εκτέλεση','Η GPU επαληθεύτηκε κατά την εκτέλεση'],
es_ES:['Aún no hay perfiles de juego. Añade un programa.','Juego añadido. Selecciona una GPU.','Se canceló la selección del ejecutable.','Selecciona una GPU y guarda o aplica el perfil.','Perfil guardado. Preferencia de GPU de Windows sin cambios.','Preferencia de GPU de Windows aplicada y verificada. Reinicia el programa si es necesario.','Se restableció la preferencia de GPU de Windows.','Perfil de juego eliminado.','La solicitud agotó el tiempo de espera. Inténtalo de nuevo.','No se pudieron actualizar los perfiles de juego.','Sin configurar','Perfil configurado','GPU aún no verificada durante la ejecución','GPU verificada durante la ejecución'],
fi_FI:['Ei vielä peliprofiileja. Lisää ohjelma.','Peli lisätty. Valitse GPU.','Suoritettavan tiedoston valinta peruutettiin.','Valitse GPU ja tallenna tai ota käyttöön.','Profiili tallennettu. Windowsin GPU-asetus ei muuttunut.','Windowsin GPU-asetus otettu käyttöön ja vahvistettu. Käynnistä ohjelma tarvittaessa uudelleen.','Windowsin GPU-asetus palautettiin oletukseksi.','Peliprofiili poistettu.','Pyyntö aikakatkaistiin. Yritä uudelleen.','Peliprofiileja ei voitu päivittää.','Ei määritetty','Profiili määritetty','GPU:ta ei ole vielä vahvistettu käytössä','GPU vahvistettu käytössä'],
fr_FR:['Aucun profil de jeu pour le moment. Ajoutez un programme.','Jeu ajouté. Sélectionnez un GPU.','Sélection de l’exécutable annulée.','Sélectionnez un GPU, puis enregistrez ou appliquez.','Profil enregistré. Préférence GPU de Windows inchangée.','Préférence GPU de Windows appliquée et vérifiée. Redémarrez le programme si nécessaire.','Préférence GPU de Windows réinitialisée par défaut.','Profil de jeu supprimé.','Délai de la requête dépassé. Réessayez.','Impossible d’actualiser les profils de jeu.','Non configuré','Profil configuré','GPU non encore vérifié en cours d’exécution','GPU vérifié en cours d’exécution'],
hu_HU:['Még nincs játékprofil. Adjon hozzá programot.','Játék hozzáadva. Válasszon GPU-t.','A futtatható fájl kiválasztása megszakadt.','Válasszon GPU-t, majd mentse vagy alkalmazza.','Profil mentve. A Windows GPU-beállítása változatlan.','A Windows GPU-beállítása alkalmazva és ellenőrizve. Szükség esetén indítsa újra a programot.','A Windows GPU-beállítása visszaállt az alapértelmezettre.','Játékprofil eltávolítva.','A kérés túllépte az időkorlátot. Próbálja újra.','Nem sikerült frissíteni a játékprofilokat.','Nincs beállítva','Profil beállítva','A GPU futás közben még nincs ellenőrizve','GPU futás közben ellenőrizve'],
it_IT:['Nessun profilo di gioco. Aggiungi un programma.','Gioco aggiunto. Seleziona una GPU.','Selezione dell’eseguibile annullata.','Seleziona una GPU, quindi salva o applica.','Profilo salvato. Preferenza GPU di Windows invariata.','Preferenza GPU di Windows applicata e verificata. Riavvia il programma se necessario.','Preferenza GPU di Windows ripristinata al valore predefinito.','Profilo di gioco rimosso.','Tempo di richiesta scaduto. Riprova.','Impossibile aggiornare i profili di gioco.','Non configurato','Profilo configurato','GPU non ancora verificata durante l’esecuzione','GPU verificata durante l’esecuzione'],
ja_JP:['ゲームプロファイルがありません。プログラムを追加してください。','ゲームが追加されました。GPU を選択してください。','実行ファイルの選択をキャンセルしました。','GPU を選択し、保存または適用してください。','プロファイルを保存しました。Windows の GPU 設定は変更されていません。','Windows の GPU 設定が適用され、確認されました。必要に応じてプログラムを再起動してください。','Windows の GPU 設定を既定値に戻しました。','ゲームプロファイルを削除しました。','要求がタイムアウトしました。再試行してください。','ゲームプロファイルを更新できませんでした。','未設定','プロファイル設定済み','実行中の GPU は未確認','実行中の GPU を確認済み'],
ko_KR:['아직 게임 프로필이 없습니다. 프로그램을 추가하세요.','게임이 추가되었습니다. GPU를 선택하세요.','실행 파일 선택이 취소되었습니다.','GPU를 선택한 후 저장하거나 적용하세요.','프로필이 저장되었습니다. Windows GPU 기본 설정은 변경되지 않았습니다.','Windows GPU 기본 설정이 적용 및 확인되었습니다. 필요한 경우 프로그램을 다시 시작하세요.','Windows GPU 기본 설정이 기본값으로 재설정되었습니다.','게임 프로필이 제거되었습니다.','요청 시간이 초과되었습니다. 다시 시도하세요.','게임 프로필을 새로 고치지 못했습니다.','구성되지 않음','프로필 구성됨','실행 중인 GPU 미확인','실행 중인 GPU 확인됨'],
nl_NL:['Nog geen gameprofielen. Voeg een programma toe.','Game toegevoegd. Selecteer een GPU.','Selectie van uitvoerbaar bestand geannuleerd.','Selecteer een GPU en sla op of pas toe.','Profiel opgeslagen. Windows-GPU-voorkeur ongewijzigd.','Windows-GPU-voorkeur toegepast en geverifieerd. Start het programma zo nodig opnieuw.','Windows-GPU-voorkeur teruggezet naar standaard.','Gameprofiel verwijderd.','De aanvraag is verlopen. Probeer opnieuw.','Gameprofielen konden niet worden vernieuwd.','Niet geconfigureerd','Profiel geconfigureerd','GPU nog niet geverifieerd tijdens uitvoering','GPU geverifieerd tijdens uitvoering'],
nb_NO:['Ingen spillprofiler ennå. Legg til et program.','Spill lagt til. Velg en GPU.','Valg av kjørbar fil ble avbrutt.','Velg en GPU og lagre eller bruk innstillingen.','Profil lagret. Windows GPU-innstilling er uendret.','Windows GPU-innstilling er brukt og bekreftet. Start programmet på nytt om nødvendig.','Windows GPU-innstilling tilbakestilt til standard.','Spillprofil fjernet.','Forespørselen ble tidsavbrutt. Prøv igjen.','Kunne ikke oppdatere spillprofiler.','Ikke konfigurert','Profil konfigurert','GPU ennå ikke bekreftet under kjøring','GPU bekreftet under kjøring'],
pl_PL:['Brak profili gier. Dodaj program.','Dodano grę. Wybierz GPU.','Anulowano wybór pliku wykonywalnego.','Wybierz GPU, a następnie zapisz lub zastosuj.','Zapisano profil. Preferencja GPU systemu Windows bez zmian.','Zastosowano i zweryfikowano preferencję GPU systemu Windows. W razie potrzeby uruchom program ponownie.','Przywrócono domyślną preferencję GPU systemu Windows.','Usunięto profil gry.','Upłynął limit czasu żądania. Spróbuj ponownie.','Nie udało się odświeżyć profili gier.','Nieskonfigurowany','Profil skonfigurowany','GPU jeszcze niezweryfikowany podczas działania','GPU zweryfikowany podczas działania'],
pt_PT:['Ainda sem perfis de jogo. Adicione um programa.','Jogo adicionado. Selecione uma GPU.','Seleção do executável cancelada.','Selecione uma GPU e guarde ou aplique.','Perfil guardado. Preferência de GPU do Windows inalterada.','Preferência de GPU do Windows aplicada e verificada. Reinicie o programa se necessário.','Preferência de GPU do Windows reposta para a predefinição.','Perfil de jogo removido.','O pedido excedeu o tempo limite. Tente novamente.','Não foi possível atualizar os perfis de jogo.','Não configurado','Perfil configurado','GPU ainda não verificada durante a execução','GPU verificada durante a execução'],
pt_BR:['Ainda não há perfis de jogos. Adicione um programa.','Jogo adicionado. Selecione uma GPU.','Seleção do executável cancelada.','Selecione uma GPU e salve ou aplique.','Perfil salvo. Preferência de GPU do Windows inalterada.','Preferência de GPU do Windows aplicada e verificada. Reinicie o programa se necessário.','Preferência de GPU do Windows restaurada para o padrão.','Perfil do jogo removido.','A solicitação expirou. Tente novamente.','Não foi possível atualizar os perfis de jogos.','Não configurado','Perfil configurado','GPU ainda não verificada em execução','GPU verificada em execução'],
ru_RU:['Игровых профилей пока нет. Добавьте программу.','Игра добавлена. Выберите GPU.','Выбор исполняемого файла отменён.','Выберите GPU, затем сохраните или примените настройку.','Профиль сохранён. Настройка GPU в Windows не изменена.','Настройка GPU в Windows применена и проверена. При необходимости перезапустите программу.','Восстановлена настройка GPU в Windows по умолчанию.','Игровой профиль удалён.','Истекло время ожидания запроса. Повторите попытку.','Не удалось обновить игровые профили.','Не настроено','Профиль настроен','GPU в запущенной программе ещё не проверен','GPU в запущенной программе проверен'],
sk_SK:['Zatiaľ žiadne herné profily. Pridajte program.','Hra pridaná. Vyberte GPU.','Výber spustiteľného súboru bol zrušený.','Vyberte GPU a uložte alebo použite nastavenie.','Profil uložený. Predvoľba GPU v systéme Windows nezmenená.','Predvoľba GPU v systéme Windows bola použitá a overená. V prípade potreby reštartujte program.','Predvoľba GPU v systéme Windows bola obnovená na predvolenú.','Herný profil odstránený.','Vypršal časový limit požiadavky. Skúste to znova.','Nepodarilo sa obnoviť herné profily.','Nenakonfigurované','Profil nakonfigurovaný','GPU za behu zatiaľ neoverené','GPU za behu overené'],
sl_SI:['Še ni profilov iger. Dodajte program.','Igra dodana. Izberite GPU.','Izbira izvršljive datoteke je preklicana.','Izberite GPU, nato shranite ali uporabite nastavitev.','Profil shranjen. Nastavitev GPU v sistemu Windows je nespremenjena.','Nastavitev GPU v sistemu Windows je uporabljena in preverjena. Po potrebi znova zaženite program.','Nastavitev GPU v sistemu Windows je ponastavljena na privzeto.','Profil igre odstranjen.','Zahteva je potekla. Poskusite znova.','Profilov iger ni bilo mogoče osvežiti.','Ni konfigurirano','Profil konfiguriran','GPU med izvajanjem še ni preverjen','GPU med izvajanjem preverjen'],
sv_SE:['Inga spelprofiler ännu. Lägg till ett program.','Spelet har lagts till. Välj en GPU.','Val av körbar fil avbröts.','Välj en GPU och spara eller verkställ.','Profilen har sparats. Windows GPU-inställning är oförändrad.','Windows GPU-inställning har verkställts och verifierats. Starta om programmet vid behov.','Windows GPU-inställning har återställts till standard.','Spelprofil borttagen.','Tidsgränsen för begäran överskreds. Försök igen.','Det gick inte att uppdatera spelprofiler.','Inte konfigurerad','Profil konfigurerad','GPU ännu inte verifierad under körning','GPU verifierad under körning'],
th_TH:['ยังไม่มีโปรไฟล์เกม เพิ่มโปรแกรมก่อน','เพิ่มเกมแล้ว เลือก GPU','ยกเลิกการเลือกไฟล์ปฏิบัติการแล้ว','เลือก GPU แล้วบันทึกหรือใช้การตั้งค่า','บันทึกโปรไฟล์แล้ว การตั้งค่า GPU ของ Windows ยังไม่เปลี่ยนแปลง','ใช้และตรวจสอบการตั้งค่า GPU ของ Windows แล้ว เริ่มโปรแกรมใหม่หากจำเป็น','คืนการตั้งค่า GPU ของ Windows เป็นค่าเริ่มต้นแล้ว','ลบโปรไฟล์เกมแล้ว','คำขอหมดเวลา ลองใหม่อีกครั้ง','ไม่สามารถรีเฟรชโปรไฟล์เกมได้','ยังไม่ได้กำหนดค่า','กำหนดค่าโปรไฟล์แล้ว','ยังไม่ได้ตรวจสอบ GPU ขณะโปรแกรมทำงาน','ตรวจสอบ GPU ขณะโปรแกรมทำงานแล้ว'],
tr_TR:['Henüz oyun profili yok. Bir program ekleyin.','Oyun eklendi. Bir GPU seçin.','Yürütülebilir dosya seçimi iptal edildi.','Bir GPU seçin, ardından kaydedin veya uygulayın.','Profil kaydedildi. Windows GPU tercihi değişmedi.','Windows GPU tercihi uygulandı ve doğrulandı. Gerekirse programı yeniden başlatın.','Windows GPU tercihi varsayılana sıfırlandı.','Oyun profili kaldırıldı.','İstek zaman aşımına uğradı. Tekrar deneyin.','Oyun profilleri yenilenemedi.','Yapılandırılmadı','Profil yapılandırıldı','GPU çalışma sırasında henüz doğrulanmadı','GPU çalışma sırasında doğrulandı'],
uk_UA:['Ігрових профілів ще немає. Додайте програму.','Гру додано. Виберіть GPU.','Вибір виконуваного файлу скасовано.','Виберіть GPU, а потім збережіть або застосуйте налаштування.','Профіль збережено. Налаштування GPU у Windows не змінено.','Налаштування GPU у Windows застосовано й перевірено. За потреби перезапустіть програму.','Відновлено налаштування GPU у Windows за замовчуванням.','Ігровий профіль видалено.','Час очікування запиту вичерпано. Спробуйте ще раз.','Не вдалося оновити ігрові профілі.','Не налаштовано','Профіль налаштовано','GPU під час роботи ще не перевірено','GPU під час роботи перевірено'],
zh_CN:['尚无游戏配置文件。请添加程序。','游戏已添加。请选择 GPU。','已取消选择可执行文件。','选择 GPU，然后保存或应用设置。','配置文件已保存。Windows GPU 首选项未更改。','Windows GPU 首选项已应用并验证。如有必要，请重新启动程序。','Windows GPU 首选项已恢复为默认值。','游戏配置文件已移除。','请求超时。请重试。','无法刷新游戏配置文件。','未配置','配置文件已配置','尚未验证运行时 GPU','已验证运行时 GPU'],
zh_TW:['尚無遊戲設定檔。請新增程式。','遊戲已新增。請選取 GPU。','已取消選取執行檔。','選取 GPU，然後儲存或套用設定。','設定檔已儲存。Windows GPU 偏好設定未變更。','Windows GPU 偏好設定已套用並驗證。如有需要，請重新啟動程式。','Windows GPU 偏好設定已還原為預設值。','遊戲設定檔已移除。','要求逾時。請重試。','無法重新整理遊戲設定檔。','未設定','設定檔已設定','尚未驗證執行時 GPU','已驗證執行時 GPU']
};
extra.en_GB=extra.en_US;extra.es_MX=extra.es_ES;
for(const locale of Object.keys(base)){
 const rows=extra[locale];if(rows?.length!==keys.length||rows.some(v=>!v))throw Error('Incomplete Game Profile locale '+locale);
 Object.assign(base[locale],Object.fromEntries(keys.map((k,i)=>[k,rows[i]])));
}
const pageLabels={
  "en_US": [
    "Profile name",
    "Path",
    "Browse for a program"
  ],
  "en_GB": [
    "Profile name",
    "Path",
    "Browse for a program"
  ],
  "cs_CZ": [
    "Název profilu",
    "Cesta",
    "Vyhledat program"
  ],
  "da_DK": [
    "Profilnavn",
    "Sti",
    "Gennemse programmer"
  ],
  "de_DE": [
    "Profilname",
    "Pfad",
    "Programm suchen"
  ],
  "el_GR": [
    "Όνομα προφίλ",
    "Διαδρομή",
    "Αναζήτηση προγράμματος"
  ],
  "es_ES": [
    "Nombre del perfil",
    "Ruta",
    "Buscar programa"
  ],
  "es_MX": [
    "Nombre del perfil",
    "Ruta",
    "Buscar programa"
  ],
  "fi_FI": [
    "Profiilin nimi",
    "Polku",
    "Selaa ohjelmia"
  ],
  "fr_FR": [
    "Nom du profil",
    "Chemin",
    "Parcourir les programmes"
  ],
  "hu_HU": [
    "Profilnév",
    "Elérési út",
    "Program tallózása"
  ],
  "it_IT": [
    "Nome profilo",
    "Percorso",
    "Cerca un programma"
  ],
  "ja_JP": [
    "プロファイル名",
    "パス",
    "プログラムを参照"
  ],
  "ko_KR": [
    "프로필 이름",
    "경로",
    "프로그램 찾아보기"
  ],
  "nl_NL": [
    "Profielnaam",
    "Pad",
    "Programma zoeken"
  ],
  "nb_NO": [
    "Profilnavn",
    "Bane",
    "Bla etter et program"
  ],
  "pl_PL": [
    "Nazwa profilu",
    "Ścieżka",
    "Przeglądaj programy"
  ],
  "pt_PT": [
    "Nome do perfil",
    "Caminho",
    "Procurar programa"
  ],
  "pt_BR": [
    "Nome do perfil",
    "Caminho",
    "Procurar programa"
  ],
  "ru_RU": [
    "Имя профиля",
    "Путь",
    "Обзор программ"
  ],
  "sk_SK": [
    "Názov profilu",
    "Cesta",
    "Vyhľadať program"
  ],
  "sl_SI": [
    "Ime profila",
    "Pot",
    "Poišči program"
  ],
  "sv_SE": [
    "Profilnamn",
    "Sökväg",
    "Bläddra efter program"
  ],
  "th_TH": [
    "ชื่อโปรไฟล์",
    "เส้นทางไฟล์",
    "เรียกดูโปรแกรม"
  ],
  "tr_TR": [
    "Profil adı",
    "Dosya yolu",
    "Program seç"
  ],
  "uk_UA": [
    "Ім’я профілю",
    "Шлях",
    "Вибрати програму"
  ],
  "zh_CN": [
    "配置文件名称",
    "路径",
    "浏览程序"
  ],
  "zh_TW": [
    "設定檔名稱",
    "路徑",
    "瀏覽程式"
  ]
};
for(const locale of Object.keys(base)){const [profileName,path,browseFile]=pageLabels[locale];Object.assign(base[locale],{profileName,path,browseFile})}
// Compose existing local-language labels; the native template inserts actual profile/GPU names.
for(const locale of Object.keys(base)){
 const d=base[locale];
 d.notifierPreference="{{arg1}} - "+d.preference+": {{arg2}}";
 d.notifierRuntime="{{arg1}} - "+d.runtimeVerified+": {{arg2}}";
}
for(const locale of ["en_US","en_GB"]){base[locale].notifierPreference="GPU preference saved: {{arg1}} - {{arg2}}";base[locale].notifierRuntime="{{arg1}} is running on {{arg2}}";}
base.th_TH.notifierPreference="ตั้งค่า GPU ของ {{arg1}} เป็น {{arg2}} แล้ว";
base.th_TH.notifierRuntime="{{arg1}} กำลังใช้ {{arg2}}";
const restartLabels={"cs_CZ":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"da_DK":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"de_DE":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"el_GR":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"en_GB":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"en_US":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"es_ES":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"es_MX":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"fi_FI":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"fr_FR":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"hu_HU":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"it_IT":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"ja_JP":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"ko_KR":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"nb_NO":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"nl_NL":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"pl_PL":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"pt_BR":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"pt_PT":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"ru_RU":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"sk_SK":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"sl_SI":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"sv_SE":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"th_TH":{"restartPrompt":"รีสตาร์ต {{arg1}} เพื่อใช้การเปลี่ยนแปลงกราฟิกหรือไม่ โปรดบันทึกความคืบหน้าก่อน เกมจะเปิดใหม่จากไฟล์โปรแกรมพร้อมอาร์กิวเมนต์เดิม โดยไม่ผ่านตัวเปิดเกมเดิม","restartStarted":"กำลังรีสตาร์ต Program"},"tr_TR":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"uk_UA":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"zh_CN":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"},"zh_TW":{"restartPrompt":"Restart {{arg1}} to apply this graphics change? Save your progress first. The game will relaunch from its executable with its original arguments, not through its original launcher.","restartStarted":"Program is restarting"}};for(const locale of Object.keys(base)){Object.assign(base[locale],restartLabels[locale]||restartLabels.en_US)}
const gpuNotifierLocales=require("../!Notifier/gpu-notifier-locales.cjs");
for(const locale of Object.keys(base)){
 const d=base[locale];Object.assign(d,gpuNotifierLocales[locale]||gpuNotifierLocales.en_US);
 d.restartRequired=locale==="th_TH"?"ต้องเริ่มโปรแกรมใหม่":"Restart required";
 d.restartNow=locale==="th_TH"?"เริ่มใหม่ตอนนี้":"Restart now";
 d.restartNotNow=locale==="th_TH"?"ไม่ใช่ตอนนี้":"Not now";
 d.restartStarted=locale==="th_TH"?"เริ่มโปรแกรมใหม่แล้ว":"Program restarted.";
}const windowsPreferenceLabels={
  cs_CZ:["Úsporný režim","Vysoký výkon","Tuto aplikaci spravujte v nastavení grafiky Windows."],
  da_DK:["Strømbesparelse","Høj ydeevne","Administrer denne app i Windows' grafikindstillinger."],
  de_DE:["Energiesparmodus","Hohe Leistung","Verwalten Sie diese App in den Windows-Grafikeinstellungen."],
  el_GR:["Εξοικονόμηση ενέργειας","Υψηλές επιδόσεις","Διαχειριστείτε αυτήν την εφαρμογή στις ρυθμίσεις γραφικών των Windows."],
  en_GB:["Power saving","High performance","Manage this app in Windows Graphics Settings."],
  en_US:["Power saving","High performance","Manage this app in Windows Graphics Settings."],
  es_ES:["Ahorro de energía","Alto rendimiento","Administra esta aplicación en la configuración de gráficos de Windows."],
  es_MX:["Ahorro de energía","Alto rendimiento","Administra esta aplicación en la configuración de gráficos de Windows."],
  fi_FI:["Virransäästö","Suuri suorituskyky","Hallitse tätä sovellusta Windowsin grafiikka-asetuksissa."],
  fr_FR:["Économie d’énergie","Performances élevées","Gérez cette application dans les paramètres graphiques de Windows."],
  hu_HU:["Energiatakarékos","Nagy teljesítmény","Kezelje ezt az alkalmazást a Windows grafikai beállításaiban."],
  it_IT:["Risparmio energia","Prestazioni elevate","Gestisci questa app nelle impostazioni grafiche di Windows."],
  ja_JP:["省電力","高パフォーマンス","このアプリは Windows のグラフィック設定で管理してください。"],
  ko_KR:["절전","고성능","Windows 그래픽 설정에서 이 앱을 관리하세요."],
  nb_NO:["Strømsparing","Høy ytelse","Administrer denne appen i grafikkinnstillingene i Windows."],
  nl_NL:["Energiebesparing","Hoge prestaties","Beheer deze app in de grafische instellingen van Windows."],
  pl_PL:["Oszczędzanie energii","Wysoka wydajność","Zarządzaj tą aplikacją w ustawieniach grafiki systemu Windows."],
  pt_BR:["Economia de energia","Alto desempenho","Gerencie este aplicativo nas configurações de gráficos do Windows."],
  pt_PT:["Poupança de energia","Alto desempenho","Faça a gestão desta aplicação nas definições gráficas do Windows."],
  ru_RU:["Энергосбережение","Высокая производительность","Управляйте этим приложением в настройках графики Windows."],
  sk_SK:["Úspora energie","Vysoký výkon","Spravujte túto aplikáciu v nastaveniach grafiky Windows."],
  sl_SI:["Varčevanje z energijo","Visoka zmogljivost","To aplikacijo upravljajte v grafičnih nastavitvah sistema Windows."],
  sv_SE:["Energibesparing","Hög prestanda","Hantera appen i Windows grafikinställningar."],
  th_TH:["ประหยัดพลังงาน","ประสิทธิภาพสูง","จัดการแอปนี้ในการตั้งค่ากราฟิกของ Windows"],
  tr_TR:["Güç tasarrufu","Yüksek performans","Bu uygulamayı Windows grafik ayarlarında yönetin."],
  uk_UA:["Енергозбереження","Висока продуктивність","Керуйте цією програмою в налаштуваннях графіки Windows."],
  zh_CN:["节能","高性能","请在 Windows 图形设置中管理此应用。"],
  zh_TW:["省電","高效能","請在 Windows 圖形設定中管理此應用程式。"]
};
for(const locale of Object.keys(base)){
 const [powerSaving,highPerformance,storeReadOnly]=windowsPreferenceLabels[locale]||windowsPreferenceLabels.en_US;
 Object.assign(base[locale],{powerSaving,highPerformance,storeReadOnly});
}
const gameProfileNotificationLabels={"cs_CZ":["Předvolba GPU změněna","Předvolba obnovena na výchozí","Hra běží na GPU"],"da_DK":["GPU-præference ændret","Gendannet til systemstandard","Spil kører på GPU"],"de_DE":["GPU-Präferenz geändert","Systemstandard wiederhergestellt","Spiel läuft auf GPU"],"el_GR":["Αλλαγή προτίμησης GPU","Επαναφορά προεπιλογής συστήματος","Παιχνίδι εκτελείται σε GPU"],"en_US":["GPU preference changed","System default restored","Game running on GPU"],"en_GB":["GPU preference changed","System default restored","Game running on GPU"],"es_ES":["Preferencia de GPU cambiada","Valor predeterminado restaurado","Juego en ejecución en GPU"],"es_MX":["Preferencia de GPU cambiada","Valor predeterminado restaurado","Juego en ejecución en GPU"],"fi_FI":["GPU-asetus muutettu","Oletusasetus palautettu","Peli käynnissä GPU:lla"],"fr_FR":["Préférence GPU modifiée","Valeur par défaut rétablie","Jeu exécuté sur le GPU"],"hu_HU":["GPU-beállítás módosítva","Rendszer alapbeállítása visszaállítva","Játék fut a GPU-n"],"it_IT":["Preferenza GPU modificata","Predefinito di sistema ripristinato","Gioco in esecuzione sulla GPU"],"ja_JP":["GPU の設定を変更","システム既定値に戻す","ゲームが GPU で実行中"],"ko_KR":["GPU 기본 설정 변경","시스템 기본값 복원","게임이 GPU에서 실행 중"],"nb_NO":["GPU-innstilling endret","Systemstandard gjenopprettet","Spill kjører på GPU"],"nl_NL":["GPU-voorkeur gewijzigd","Systeemstandaard hersteld","Game draait op GPU"],"pl_PL":["Zmieniono preferencję GPU","Przywrócono ustawienia domyślne","Gra uruchomiona na GPU"],"pt_BR":["Preferência de GPU alterada","Padrão do sistema restaurado","Jogo em execução na GPU"],"pt_PT":["Preferência de GPU alterada","Predefinição do sistema restaurada","Jogo em execução na GPU"],"ru_RU":["Настройка GPU изменена","Системное значение восстановлено","Игра запущена на GPU"],"sk_SK":["Preferencia GPU zmenená","Predvolené nastavenie obnovené","Hra beží na GPU"],"sl_SI":["Nastavitev GPU spremenjena","Obnovljena sistemska privzeta nastavitev","Igra se izvaja na GPU"],"sv_SE":["GPU-inställning ändrad","Systemstandard återställd","Spelet körs på GPU"],"th_TH":["เปลี่ยนการตั้งค่า GPU","คืนค่าเริ่มต้นของระบบ","เกมกำลังทำงานบน GPU"],"tr_TR":["GPU tercihi değiştirildi","Sistem varsayılanı geri yüklendi","Oyun GPU üzerinde çalışıyor"],"uk_UA":["Параметр GPU змінено","Системне значення відновлено","Гра працює на GPU"],"zh_CN":["GPU 首选项已更改","已恢复系统默认设置","游戏正在 GPU 上运行"],"zh_TW":["GPU 偏好設定已變更","已還原系統預設值","遊戲正在 GPU 上執行"]};
for(const locale of Object.keys(base)){const [noticePreference,noticeDefault,noticeRuntime]=gameProfileNotificationLabels[locale]||gameProfileNotificationLabels.en_US; Object.assign(base[locale],{noticePreference,noticeDefault,noticeRuntime});}
// Read-only list subtitle; the Detail policy remains the evidenced Windows selection.
const storeManagedLabels={
  "cs_CZ": "Spravováno v nastavení grafiky Windows",
  "da_DK": "Administreres af Windows' grafikindstillinger",
  "de_DE": "Verwaltet durch Windows-Grafikeinstellungen",
  "el_GR": "Διαχείριση μέσω των ρυθμίσεων γραφικών των Windows",
  "en_GB": "Managed by Windows Graphics Settings",
  "en_US": "Managed by Windows Graphics Settings",
  "es_ES": "Administrado por la configuración de gráficos de Windows",
  "es_MX": "Administrado por la configuración de gráficos de Windows",
  "fi_FI": "Windowsin grafiikka-asetusten hallinnassa",
  "fr_FR": "Géré par les paramètres graphiques de Windows",
  "hu_HU": "A Windows grafikai beállításai kezelik",
  "it_IT": "Gestito dalle impostazioni di grafica di Windows",
  "ja_JP": "Windows のグラフィック設定で管理",
  "ko_KR": "Windows 그래픽 설정에서 관리",
  "nb_NO": "Administreres av Windows' grafikkinnstillinger",
  "nl_NL": "Beheerd door de grafische instellingen van Windows",
  "pl_PL": "Zarządzane przez ustawienia grafiki systemu Windows",
  "pt_BR": "Gerenciado pelas configurações de gráficos do Windows",
  "pt_PT": "Gerido pelas definições de gráficos do Windows",
  "ru_RU": "Управляется настройками графики Windows",
  "sk_SK": "Spravované v nastaveniach grafiky Windows",
  "sl_SI": "Upravljajo nastavitve grafike sistema Windows",
  "sv_SE": "Hanteras av grafikinställningarna i Windows",
  "th_TH": "จัดการโดยการตั้งค่ากราฟิกของ Windows",
  "tr_TR": "Windows Grafik Ayarları tarafından yönetiliyor",
  "uk_UA": "Керується налаштуваннями графіки Windows",
  "zh_CN": "由 Windows 图形设置管理",
  "zh_TW": "由 Windows 圖形設定管理"
};
for(const locale of Object.keys(base))base[locale].storeManaged=storeManagedLabels[locale]||storeManagedLabels.en_US;
/* Restart outcome is separate from the verified saved preference; a successful
 * CreateProcess is only a launch, not proof the game is ready. */
for(const locale of Object.keys(base)){
 const th=locale==="th_TH";
 base[locale].restartPending=th?"กำลังเริ่มโปรแกรมใหม่…":"Restarting the program…";
 base[locale].restartStarted=th?"เริ่มโปรเซสใหม่แล้ว ยังไม่ได้ยืนยันว่าเกมพร้อมใช้งาน":"New process launched. Game readiness is not verified.";
 base[locale].restartUnconfirmed=th?"ไม่สามารถยืนยันการรีสตาร์ตโปรแกรมได้ หากจำเป็นให้เปิดใหม่จากตัวเปิดเกมเดิม":"Could not confirm program restart. If needed, reopen it using its original launcher.";
}
const oldOpenShare=require("../!Notifier/open-share-notifier-locales.cjs");
for(const locale of Object.keys(base))base[locale].notifierOpenShare=oldOpenShare[locale]||oldOpenShare.en_US;
module.exports=base;
