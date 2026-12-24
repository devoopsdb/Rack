use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Az,
    Ru,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "az" => Some(Self::Az),
            "ru" => Some(Self::Ru),
            "en" => Some(Self::En),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Az => "az",
            Self::Ru => "ru",
            Self::En => "en",
        }
    }
}

macro_rules! message_catalog {
    ($( $variant:ident => ($az:literal, $ru:literal, $en:literal) ),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($variant),+
        }

        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$variant),+];

            pub fn translations(self) -> [&'static str; 3] {
                match self {
                    $(Key::$variant => [$az, $ru, $en]),+
                }
            }

            pub fn tr(self, lang: Lang) -> &'static str {
                let [az, ru, en] = self.translations();
                match lang {
                    Lang::Az => az,
                    Lang::Ru => ru,
                    Lang::En => en,
                }
            }
        }
    };
}

message_catalog! {
    Validation => ("Məlumatlar düzgün deyil", "Некорректные данные", "Invalid input"),
    NotFound => ("Tapılmadı", "Не найдено", "Not found"),
    Duplicate => ("Bu ad artıq mövcuddur", "Такое название уже существует", "This name already exists"),
    CategoryInUse => ("Kateqoriya istifadə olunur və silinə bilməz", "Категория используется и не может быть удалена", "Category is in use and cannot be deleted"),
    RecipientInUse => ("Təhvil alan istifadə olunur və silinə bilməz", "Получатель используется и не может быть удалён", "Recipient is in use and cannot be deleted"),
    SupplierInUse => ("Təchizatçı istifadə olunur və silinə bilməz", "Поставщик используется и не может быть удалён", "Supplier is in use and cannot be deleted"),
    InsufficientStock => ("Stokda kifayət qədər məhsul yoxdur", "Недостаточно товара на складе", "Insufficient stock"),
    CancelInsufficientStock => ("Mədaxili ləğv etmək üçün stokda kifayət qədər məhsul yoxdur", "Недостаточно товара для отмены прихода", "Insufficient stock to cancel this inflow"),
    OutOfStock => ("Məhsul stokda yoxdur", "Товара нет в наличии", "Item is out of stock"),
    InvalidImage => ("Şəkil faylı düzgün deyil", "Недопустимый файл изображения", "Invalid image file"),
    FileBusy => ("Fayl başqa proqramda açıqdır", "Файл открыт в другой программе", "File is open in another application"),
    DbError => ("Verilənlər bazası xətası", "Ошибка базы данных", "Database error"),
    IoError => ("Fayl əməliyyatı xətası", "Ошибка ввода-вывода", "File operation error"),
    SchemaFromFuture => ("Verilənlər bazası daha yeni versiya tələb edir", "База данных создана более новой версией", "Database was created by a newer version"),
    Internal => ("Daxili xəta", "Внутренняя ошибка", "Internal error"),
    NameRequired => ("Ad boş ola bilməz", "Название не может быть пустым", "Name is required"),
    NameTooLong => ("Ad maksimum {0} simvol ola bilər", "Название не должно превышать {0} символов", "Name must be at most {0} characters"),
    CategoryRequired => ("Kateqoriya qeyd edin", "Укажите категорию", "Category is required"),
    RecipientRequired => ("Təhvil alanı qeyd edin", "Укажите получателя", "Recipient is required"),
    NoteTooLong => ("Qeyd maksimum {0} simvol ola bilər", "Примечание не должно превышать {0} символов", "Note must be at most {0} characters"),
    InvalidQuantity => ("Miqdar düzgün deyil", "Некорректное количество", "Invalid quantity"),
    InvalidDateTime => ("Tarix və ya vaxt düzgün deyil", "Некорректная дата или время", "Invalid date or time"),
    FutureDateTime => ("Gələcək tarix və vaxt qadağandır", "Будущие дата и время запрещены", "Future date and time are not allowed"),
    InvalidDate => ("Tarix düzgün deyil", "Некорректная дата", "Invalid date"),
    InvalidDateRange => ("Başlanğıc tarixi bitiş tarixindən sonra ola bilməz", "Начальная дата не может быть позже конечной", "Start date cannot be after end date"),
    InvalidLanguage => ("Dil düzgün deyil", "Недопустимый язык", "Invalid language"),
    NoIssueLines => ("Ən azı bir məhsul seçin", "Выберите хотя бы один товар", "Select at least one item"),
    DuplicateLine => ("Eyni məhsul təkrar seçilib", "Один и тот же товар выбран дважды", "Duplicate item line"),
    InvalidPhone => ("Telefon nömrəsi düzgün deyil", "Некорректный номер телефона", "Invalid phone number"),
    PhoneRequiresSupplier => ("Təchizatçı telefonu üçün əvvəlcə təchizatçı adını qeyd edin", "Укажите имя поставщика перед вводом телефона", "Enter a supplier name before entering a supplier phone"),
    DatabaseLock => ("Verilənlər bazası kilidi əlçatan deyil", "Блокировка базы данных недоступна", "Database lock is unavailable"),
    MonthJan => ("Yanvar", "Январь", "January"),
    MonthFeb => ("Fevral", "Февраль", "February"),
    MonthMar => ("Mart", "Март", "March"),
    MonthApr => ("Aprel", "Апрель", "April"),
    MonthMay => ("May", "Май", "May"),
    MonthJun => ("İyun", "Июнь", "June"),
    MonthJul => ("İyul", "Июль", "July"),
    MonthAug => ("Avqust", "Август", "August"),
    MonthSep => ("Sentyabr", "Сентябрь", "September"),
    MonthOct => ("Oktyabr", "Октябрь", "October"),
    MonthNov => ("Noyabr", "Ноябрь", "November"),
    MonthDec => ("Dekabr", "Декабрь", "December"),
    WeekdayMon => ("B.e.", "Пн", "Mon"),
    WeekdayTue => ("Ç.a.", "Вт", "Tue"),
    WeekdayWed => ("Ç.", "Ср", "Wed"),
    WeekdayThu => ("C.a.", "Чт", "Thu"),
    WeekdayFri => ("C.", "Пт", "Fri"),
    WeekdaySat => ("Ş.", "Сб", "Sat"),
    WeekdaySun => ("B.", "Вс", "Sun"),
    PeriodAllTime => ("Bütün dövr", "За всё время", "All time"),
    PeriodToday => ("Bu gün", "Сегодня", "Today"),
    PeriodLast7 => ("Son 7 gün", "Последние 7 дней", "Last 7 days"),
    PeriodLast30 => ("Son 30 gün", "Последние 30 дней", "Last 30 days"),
    PeriodCustom => ("Fərdi dövr", "Выбранный период", "Custom period"),
    StatusInStock => ("Stokda var", "В наличии", "In stock"),
    StatusLow => ("Azalır", "Заканчивается", "Low stock"),
    StatusOut => ("Stokda yoxdur", "Нет в наличии", "Out of stock"),
    TypeInflow => ("Mədaxil", "Поступление", "Inflow"),
    TypeOutflow => ("Məxaric", "Выдача", "Outflow"),
    StockOnHandLabel => ("Anbar qalığı", "Остаток на складе", "Stock on hand"),
    ReceivedLabel => ("Dövr üzrə mədaxil", "Поступило за период", "Received for period"),
    IssuedLabel => ("Dövr üzrə məxaric", "Выдано за период", "Issued for period"),
    OperationsLabel => ("Əməliyyatlar", "Операции", "Operations"),
    RecipientsLabel => ("Təhvil alanlar", "Получатели", "Recipients"),
    OutOfStockLabel => ("Stokda olmayan məhsullar", "Нет в наличии", "Out of stock items"),
}

pub fn tr(lang: Lang, key: Key) -> &'static str {
    key.tr(lang)
}

pub fn tr1(lang: Lang, key: Key, a: impl std::fmt::Display) -> String {
    tr(lang, key).replace("{0}", &a.to_string())
}

pub fn tr2(lang: Lang, key: Key, a: impl std::fmt::Display, b: impl std::fmt::Display) -> String {
    tr(lang, key)
        .replace("{0}", &a.to_string())
        .replace("{1}", &b.to_string())
}

pub fn month_name(lang: Lang, month: u32) -> &'static str {
    let key = match month {
        1 => Key::MonthJan,
        2 => Key::MonthFeb,
        3 => Key::MonthMar,
        4 => Key::MonthApr,
        5 => Key::MonthMay,
        6 => Key::MonthJun,
        7 => Key::MonthJul,
        8 => Key::MonthAug,
        9 => Key::MonthSep,
        10 => Key::MonthOct,
        11 => Key::MonthNov,
        _ => Key::MonthDec,
    };
    tr(lang, key)
}

pub fn weekday_labels(lang: Lang) -> [&'static str; 7] {
    [
        tr(lang, Key::WeekdayMon),
        tr(lang, Key::WeekdayTue),
        tr(lang, Key::WeekdayWed),
        tr(lang, Key::WeekdayThu),
        tr(lang, Key::WeekdayFri),
        tr(lang, Key::WeekdaySat),
        tr(lang, Key::WeekdaySun),
    ]
}

pub fn contains_cyrillic(value: &str) -> bool {
    value.chars().any(|c| {
        matches!(
            c,
            '\u{0400}'..='\u{04FF}'
                | '\u{0500}'..='\u{052F}'
                | '\u{2DE0}'..='\u{2DFF}'
                | '\u{A640}'..='\u{A69F}'
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_three_non_empty_translations() {
        for key in Key::ALL {
            for text in key.translations() {
                assert!(!text.trim().is_empty(), "empty translation for {key:?}");
            }
        }
    }

    #[test]
    fn catalog_az_literals_have_no_cyrillic() {
        for key in Key::ALL {
            assert!(
                !contains_cyrillic(key.translations()[0]),
                "cyrillic in az literal for {key:?}"
            );
        }
    }

    #[test]
    fn translations_switch_with_language() {
        assert_eq!(tr(Lang::Az, Key::Duplicate), "Bu ad artıq mövcuddur");
        assert_eq!(
            tr(Lang::Ru, Key::Duplicate),
            "Такое название уже существует"
        );
        assert_eq!(tr(Lang::En, Key::Duplicate), "This name already exists");
        assert_eq!(
            tr1(Lang::En, Key::NameTooLong, 12),
            "Name must be at most 12 characters"
        );
        assert_eq!(
            tr2(Lang::En, Key::NoteTooLong, 1, 2),
            "Note must be at most 1 characters"
        );
    }

    #[test]
    fn report_labels_are_localized() {
        assert_eq!(month_name(Lang::Az, 1), "Yanvar");
        assert_eq!(month_name(Lang::Ru, 12), "Декабрь");
        assert_eq!(month_name(Lang::En, 6), "June");
        assert_eq!(weekday_labels(Lang::En)[0], "Mon");
        assert_eq!(weekday_labels(Lang::Ru)[6], "Вс");
        assert_eq!(tr(Lang::Az, Key::StatusOut), "Stokda yoxdur");
        assert_eq!(tr(Lang::Az, Key::TypeOutflow), "Məxaric");
        assert_eq!(
            tr(Lang::En, Key::SupplierInUse),
            "Supplier is in use and cannot be deleted"
        );
        assert_eq!(tr(Lang::En, Key::InvalidPhone), "Invalid phone number");
        assert!(!tr(Lang::Az, Key::PhoneRequiresSupplier).is_empty());
    }
}
