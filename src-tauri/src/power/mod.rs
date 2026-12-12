use crate::error::{GamePilotError, Result as GamePilotResult};
use crate::storage::models::*;
use windows::core::*;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::System::Power::{
    PowerEnumerate, PowerGetActiveScheme, PowerReadFriendlyName, PowerSetActiveScheme,
    ACCESS_SCHEME, ACCESS_SUBGROUP,
};

const ULTIMATE_PERFORMANCE_GUID: &str = "{E9A42B02-D5DF-448D-AA00-03F14749EB61}";
const HIGH_PERFORMANCE_GUID: &str = "{8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C}";

pub struct PowerManager;

impl PowerManager {
    pub fn new() -> GamePilotResult<Self> {
        Ok(Self)
    }

    pub async fn get_power_plans(&self) -> GamePilotResult<Vec<PowerPlan>> {
        let mut plans = Vec::new();
        let active_guid = Self::get_active_scheme_guid()?;

        unsafe {
            let mut index = 0u32;
            loop {
                let mut scheme_guid = GUID::default();
                let mut buffer_size = std::mem::size_of::<GUID>() as u32;

                let result = PowerEnumerate(
                    None,
                    None,
                    None,
                    ACCESS_SCHEME,
                    index,
                    Some(&mut scheme_guid as *mut _ as *mut _),
                    &mut buffer_size,
                );

                if result.0 == 259 {
                    // ERROR_NO_MORE_ITEMS
                    break;
                }

                if result.0 != 0 {
                    return Err(GamePilotError::OperationFailed(format!(
                        "PowerEnumerate failed at plan index {index}: {}",
                        result.0
                    )));
                }

                // Get friendly name
                let name = Self::read_friendly_name(&scheme_guid)?
                    .unwrap_or_else(|| "Unknown".to_string());

                // Get description
                let description = Self::read_description(&scheme_guid)?
                    .unwrap_or_else(|| "No description".to_string());

                // Check if active
                let is_active = active_guid == scheme_guid;

                // Check if default
                let is_default = Self::is_default_scheme(&scheme_guid);

                plans.push(PowerPlan {
                    guid: Self::guid_to_string(&scheme_guid),
                    name,
                    description,
                    is_active,
                    is_default,
                });

                index += 1;
            }
        }

        Ok(plans)
    }

    pub async fn get_active_plan(&self) -> GamePilotResult<PowerPlan> {
        let plans = self.get_power_plans().await?;

        plans
            .into_iter()
            .find(|p| p.is_active)
            .ok_or_else(|| GamePilotError::NotFound("No active power plan found".to_string()))
    }

    pub async fn get_best_performance_plan(&self) -> GamePilotResult<Option<PowerPlan>> {
        let plans = self.get_power_plans().await?;
        Ok(Self::select_performance_plan(&plans))
    }

    fn select_performance_plan(plans: &[PowerPlan]) -> Option<PowerPlan> {
        [ULTIMATE_PERFORMANCE_GUID, HIGH_PERFORMANCE_GUID]
            .iter()
            .find_map(|guid| {
                plans
                    .iter()
                    .find(|plan| plan.guid.eq_ignore_ascii_case(guid))
                    .cloned()
            })
    }

    pub async fn set_active_plan(&self, guid_str: &str) -> GamePilotResult<()> {
        let guid = Self::string_to_guid(guid_str)?;
        let guid_text = Self::guid_to_string(&guid);
        let available_plans = self.get_power_plans().await?;
        if !available_plans
            .iter()
            .any(|plan| plan.guid.eq_ignore_ascii_case(&guid_text))
        {
            return Err(GamePilotError::InvalidArgument(
                "The requested power plan is not available on this system".to_string(),
            ));
        }

        unsafe {
            let result = PowerSetActiveScheme(None, Some(&guid));
            if result.0 != 0 {
                return Err(GamePilotError::OperationFailed(format!(
                    "Windows could not activate the power plan (error {})",
                    result.0
                )));
            }
        }

        let active_plan = self.get_active_plan().await?;
        if !active_plan.guid.eq_ignore_ascii_case(&guid_text) {
            return Err(GamePilotError::OperationFailed(format!(
                "Windows reported success, but the active power plan is still '{}'",
                active_plan.name
            )));
        }

        Ok(())
    }

    // Aliases for command handlers
    pub async fn get_active_power_plan(&self) -> GamePilotResult<PowerPlan> {
        self.get_active_plan().await
    }

    pub async fn set_power_plan(&self, guid_str: &str) -> GamePilotResult<String> {
        self.set_active_plan(guid_str).await?;
        Ok("Power plan set successfully".to_string())
    }

    fn read_friendly_name(scheme_guid: &GUID) -> GamePilotResult<Option<String>> {
        unsafe {
            let mut buffer_size = 0u32;
            let result = PowerReadFriendlyName(
                None,
                Some(scheme_guid as *const _),
                None,
                None,
                None,
                &mut buffer_size,
            );

            if result.0 != 0 || buffer_size == 0 {
                return Ok(None);
            }

            let mut buffer = vec![0u16; buffer_size as usize / 2];
            let result = PowerReadFriendlyName(
                None,
                Some(scheme_guid as *const _),
                None,
                None,
                Some(buffer.as_mut_ptr() as *mut _),
                &mut buffer_size,
            );

            if result.0 != 0 {
                return Ok(None);
            }

            let name = String::from_utf16_lossy(&buffer)
                .trim_end_matches('\0')
                .to_string();
            Ok(Some(name))
        }
    }

    fn read_description(scheme_guid: &GUID) -> GamePilotResult<Option<String>> {
        unsafe {
            // Use the first subgroup's friendly name as supplemental plan detail.
            let mut sub_guid = GUID::default();
            let mut buffer_size = std::mem::size_of::<GUID>() as u32;

            let result = PowerEnumerate(
                None,
                Some(scheme_guid as *const _),
                None,
                ACCESS_SUBGROUP,
                0,
                Some(&mut sub_guid as *mut _ as *mut _),
                &mut buffer_size,
            );

            if result.0 != 0 {
                return Ok(None);
            }

            // Now read the friendly name of the subgroup
            let mut buffer_size = 0u32;
            let result = PowerReadFriendlyName(
                None,
                Some(scheme_guid as *const _),
                Some(&sub_guid as *const _),
                None,
                None,
                &mut buffer_size,
            );

            if result.0 != 0 || buffer_size == 0 {
                return Ok(None);
            }

            let mut buffer = vec![0u16; buffer_size as usize / 2];
            let result = PowerReadFriendlyName(
                None,
                Some(scheme_guid as *const _),
                Some(&sub_guid as *const _),
                None,
                Some(buffer.as_mut_ptr() as *mut _),
                &mut buffer_size,
            );

            if result.0 != 0 {
                return Ok(None);
            }

            let desc = String::from_utf16_lossy(&buffer)
                .trim_end_matches('\0')
                .to_string();
            Ok(Some(desc))
        }
    }

    fn get_active_scheme_guid() -> GamePilotResult<GUID> {
        unsafe {
            let mut active_guid_ptr: *mut GUID = std::ptr::null_mut();
            let result = PowerGetActiveScheme(None, &mut active_guid_ptr);
            if result.0 != 0 {
                return Err(GamePilotError::OperationFailed(format!(
                    "PowerGetActiveScheme failed with error {}",
                    result.0
                )));
            }
            if active_guid_ptr.is_null() {
                return Err(GamePilotError::OperationFailed(
                    "Windows returned an empty active power scheme".to_string(),
                ));
            }

            let active_guid = *active_guid_ptr;
            let _ = LocalFree(HLOCAL(active_guid_ptr.cast()));
            Ok(active_guid)
        }
    }

    fn is_default_scheme(scheme_guid: &GUID) -> bool {
        // Windows built-in power scheme GUIDs
        let max_power_savings = GUID::from_u128(0xA1841308_3541_4FAB_BC81_F71556F20B4A);
        let min_power_savings = GUID::from_u128(0x8C5E7FDA_E8BF_4A96_9A85_A6E23A8C635C);
        let typical_power_savings = GUID::from_u128(0x381B4222_F694_41F0_9685_FF5BB260DF2E);

        *scheme_guid == max_power_savings
            || *scheme_guid == min_power_savings
            || *scheme_guid == typical_power_savings
    }

    fn guid_to_string(guid: &GUID) -> String {
        format!(
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
            guid.data1,
            guid.data2,
            guid.data3,
            guid.data4[0],
            guid.data4[1],
            guid.data4[2],
            guid.data4[3],
            guid.data4[4],
            guid.data4[5],
            guid.data4[6],
            guid.data4[7]
        )
    }

    fn string_to_guid(s: &str) -> GamePilotResult<GUID> {
        let invalid = || GamePilotError::InvalidArgument("Invalid GUID format".to_string());
        let text = s.trim();
        let text = match (text.starts_with('{'), text.ends_with('}')) {
            (true, true) => &text[1..text.len() - 1],
            (false, false) => text,
            _ => return Err(invalid()),
        };

        let compact = if text.len() == 36 {
            if ![8, 13, 18, 23]
                .iter()
                .all(|&index| text.as_bytes().get(index) == Some(&b'-'))
            {
                return Err(invalid());
            }
            text.replace('-', "")
        } else if text.len() == 32 {
            text.to_string()
        } else {
            return Err(invalid());
        };
        if !compact.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(invalid());
        }

        let value = u128::from_str_radix(&compact, 16).map_err(|_| invalid())?;
        Ok(GUID::from_u128(value))
    }
}

#[cfg(test)]
mod tests {
    use super::PowerManager;
    use crate::storage::models::PowerPlan;

    #[test]
    fn parses_and_formats_windows_power_scheme_guid() {
        let guid = PowerManager::string_to_guid("{8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C}")
            .expect("valid canonical GUID should parse");
        assert_eq!(
            PowerManager::guid_to_string(&guid),
            "{8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C}"
        );
    }

    #[test]
    fn rejects_malformed_power_scheme_guid() {
        assert!(PowerManager::string_to_guid("{8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C").is_err());
        assert!(PowerManager::string_to_guid("not-a-guid").is_err());
    }

    #[test]
    fn selects_the_highest_installed_known_performance_plan() {
        let high = PowerPlan {
            guid: "{8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C}".to_string(),
            name: "High performance".to_string(),
            description: String::new(),
            is_active: true,
            is_default: false,
        };
        let ultimate = PowerPlan {
            guid: "{E9A42B02-D5DF-448D-AA00-03F14749EB61}".to_string(),
            name: "Ultimate Performance".to_string(),
            description: String::new(),
            is_active: false,
            is_default: false,
        };

        assert_eq!(
            PowerManager::select_performance_plan(&[high.clone(), ultimate.clone()])
                .map(|plan| plan.guid),
            Some(ultimate.guid)
        );
        assert_eq!(
            PowerManager::select_performance_plan(&[high.clone()]).map(|plan| plan.guid),
            Some(high.guid)
        );
    }

    #[test]
    fn does_not_guess_at_unknown_performance_schemes() {
        let balanced = PowerPlan {
            guid: "{381B4222-F694-41F0-9685-FF5BB260DF2E}".to_string(),
            name: "Gaming Turbo".to_string(),
            description: String::new(),
            is_active: true,
            is_default: true,
        };
        assert!(PowerManager::select_performance_plan(&[balanced]).is_none());
    }
}
