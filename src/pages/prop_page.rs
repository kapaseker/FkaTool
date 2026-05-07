use iced::widget::{column, row, scrollable, space, text};
use iced::{Element, Length};

use crate::app::PropState;
use crate::message::Message;
use crate::platform::DeviceProp;
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::search_input::search_input;

pub struct PropPage;

impl PropPage {
    pub fn view(state: &PropState) -> Element<'_, Message> {
        let mut refresh_option = IconButtonOption::new(image::ICON_REFRESH);
        refresh_option
            .tip(strings::TOOLTIP_REFRESH)
            .on_press(Message::DeviceLoadProps);
        let refresh_button = icon_button(refresh_option);

        let header = row![
            {
                let mut opt = IconButtonOption::new(image::ICON_BACK);
                opt.on_press(Message::NavigateToDevice);
                icon_button(opt)
            },
            text(strings::DEVICE_PROPS_TITLE).size(dimens::TEXT_SIZE_TITLE),
            space::horizontal(),
            refresh_button,
        ]
        .spacing(dimens::SPACING_MEDIUM)
        .align_y(iced::Alignment::Center);

        let search_el = search_input(
            strings::PROP_SEARCH_PLACEHOLDER,
            &state.prop_search_query,
            |s| Message::PropSearchChanged(s),
            Message::PropSearchClear,
        );

        let mut props_content = column![].spacing(dimens::SPACING_SMALL);

        if state.loading_props {
            props_content = props_content.push(text(strings::LOADING_PROPS));
        } else if state.props.is_empty() {
            props_content = props_content.push(text(strings::NO_PROPS));
        } else {
            let query = state.prop_search_query.to_lowercase();
            let filtered: Vec<&DeviceProp> = state
                .props
                .iter()
                .filter(|p| query.is_empty() || p.key.to_lowercase().contains(&query))
                .collect();

            if filtered.is_empty() {
                props_content = props_content.push(text(strings::NO_MATCHING_PROPS));
            } else {
                for prop in &filtered {
                    let prop_row = row![
                        text(&prop.key)
                            .size(dimens::TEXT_SIZE_DEFAULT)
                            .width(Length::FillPortion(2)),
                        text(&prop.value)
                            .size(dimens::TEXT_SIZE_DEFAULT)
                            .width(Length::FillPortion(3))
                            .style(text::secondary),
                    ]
                    .spacing(dimens::SPACING_MEDIUM);
                    props_content = props_content.push(prop_row);
                }
            }
        }

        column![
            header,
            search_el,
            scrollable(props_content).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_MEDIUM)
        .padding(dimens::PADDING_LARGE)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
