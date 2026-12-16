//! In-app Preset Editor modal overlay (parity with legacy PresetEditorWindow.cs + AMD TCTL support).

use iced::widget::{button, column, container, opaque, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use crate::modal_focus;
use crate::theme;

#[derive(Debug, Clone)]
pub struct PresetEditorDraft {
    pub profile_title: String,
    pub is_amd: bool,
    pub pl1: String,
    pub pl2: String,
    pub sst_min: String,
    pub sst_max: String,
    pub tctl_c: String,
    pub ts_epp: String,
    pub win_epp: String,
}

#[derive(Debug, Clone)]
pub enum PresetField {
    Pl1,
    Pl2,
    SstMin,
    SstMax,
    TctlC,
    TsEpp,
    WinEpp,
}

pub fn view<'a, Message: Clone + 'a>(
    draft: &'a PresetEditorDraft,
    on_field: impl Fn(PresetField, String) -> Message + Copy + 'a,
    on_reset: Message,
    on_cancel: Message,
    on_save: Message,
) -> Element<'a, Message> {
    let pl1_label = if draft.is_amd {
        "STAPM Sustained (Watt)"
    } else {
        "PL1 Sustained (Watt)"
    };
    let pl2_label = if draft.is_amd {
        "FAST PPT Boost (Watt)"
    } else {
        "PL2 Short Boost (Watt)"
    };

    let row_power = row![
        field_input(
            pl1_label,
            &draft.pl1,
            move |v| on_field(PresetField::Pl1, v),
            on_save.clone(),
        ),
        field_input(
            pl2_label,
            &draft.pl2,
            move |v| on_field(PresetField::Pl2, v),
            on_save.clone(),
        ),
    ]
    .spacing(12);

    let row_mid = if draft.is_amd {
        row![
            field_input(
                "TCTL Temp Limit (70–98 °C)",
                &draft.tctl_c,
                move |v| on_field(PresetField::TctlC, v),
                on_save.clone(),
            ),
            field_input(
                "Windows EPP (0–100%)",
                &draft.win_epp,
                move |v| on_field(PresetField::WinEpp, v),
                on_save.clone(),
            ),
        ]
        .spacing(12)
    } else {
        row![
            field_input(
                "SpeedShift Min (1–60x)",
                &draft.sst_min,
                move |v| on_field(PresetField::SstMin, v),
                on_save.clone(),
            ),
            field_input(
                "SpeedShift Max (1–60x)",
                &draft.sst_max,
                move |v| on_field(PresetField::SstMax, v),
                on_save.clone(),
            ),
        ]
        .spacing(12)
    };

    let mut fields = column![row_power, row_mid].spacing(12);

    if !draft.is_amd {
        let row_epp = row![
            field_input(
                "ThrottleStop EPP (0–255)",
                &draft.ts_epp,
                move |v| on_field(PresetField::TsEpp, v),
                on_save.clone(),
            ),
            field_input(
                "Windows EPP (0–100%)",
                &draft.win_epp,
                move |v| on_field(PresetField::WinEpp, v),
                on_save.clone(),
            ),
        ]
        .spacing(12);
        fields = fields.push(row_epp);
    }

    let actions = row![
        button(text("Reset Default").size(12))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(on_reset),
        space::horizontal(),
        button(text("Batal").size(12))
            .padding([8, 12])
            .style(theme::accent_button(theme::BG_CARD, theme::BORDER_SUBTLE))
            .on_press(on_cancel),
        button(text("Simpan Preset").size(12))
            .padding([8, 16])
            .style(theme::accent_button(theme::ACCENT_VOLT, theme::ACCENT_VOLT))
            .on_press(on_save),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let card = container(
        column![
            row![
                text(format!("Sesuaikan Preset: {}", draft.profile_title))
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                space::horizontal(),
                text("Enter simpan • Esc batal")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .align_y(Alignment::Center),
            text(
                "Ubah TDP & EPP sesuai sweet spot laptop Anda. Nilai otomatis di-clamp ke batas aman hardware sebelum disimpan."
            )
            .size(12)
            .color(theme::TEXT_SECONDARY),
            fields,
            actions,
        ]
        .spacing(14),
    )
    .width(Length::Fixed(500.0))
    .padding(22)
    .style(theme::card_elevated_style);

    opaque(
        container(card)
            .id(modal_focus::scope_id())
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::modal_backdrop_style),
    )
}

fn field_input<'a, Message: Clone + 'a>(
    label: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Message,
) -> Element<'a, Message> {
    column![
        text(label).size(11.5).color(theme::TEXT_SECONDARY),
        text_input("", value)
            .on_input(on_input)
            .on_submit(on_submit)
            .padding([7, 10])
            .size(12.5)
            .style(theme::dark_text_input),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}
