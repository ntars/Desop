//! 资源管理器右键菜单扩展（T-M4-14）。
//!
//! 手册写的是 `ContextMenuHandlers`（COM 扩展），那需要一个注册到系统里的 DLL 并在
//! 资源管理器进程内加载——和「全局钩子注入」是同一类风险。这里用**静态动词**（`shell\<名字>\command`），
//! 纯注册表、无 DLL、卸载即净，覆盖「用 Desop 打开」这一条需求。
//! HKCU 下写，不需要管理员权限。

use anyhow::Result;
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE,
    REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ,
};

const FILE_MENU: &str = r"Software\Classes\*\shell\Desop";
const DIR_MENU: &str = r"Software\Classes\Directory\shell\Desop";
const BG_MENU: &str = r"Software\Classes\Directory\Background\shell\Desop";

/// 转 UTF-16 并补 NUL（注册表 API 要的是以 NUL 结尾的宽字符串）。
pub(crate) fn wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

pub(crate) fn set_string(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let p = wide(path);
    let mut key = HKEY::default();
    // SAFETY: 键在成功后由本函数关闭；值缓冲在调用期间有效。
    unsafe {
        let rc = RegCreateKeyExW(
            root,
            PCWSTR(p.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if rc != ERROR_SUCCESS {
            anyhow::bail!("RegCreateKeyExW({path}) 失败：{}", rc.0);
        }
        let n = wide(name);
        let v = wide(value);
        // 只写到 NUL 之前（含）不影响语义，多传一个 NUL 也安全
        let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
        let rc = RegSetValueExW(key, PCWSTR(n.as_ptr()), None, REG_SZ, Some(bytes));
        let _ = RegCloseKey(key);
        if rc != ERROR_SUCCESS {
            anyhow::bail!("RegSetValueExW({path}\\{name}) 失败：{}", rc.0);
        }
    }
    Ok(())
}

/// 删一个值。键或值不存在都算成功（卸载路径要幂等）。
pub(crate) fn delete_value(
    root: HKEY,
    path: &str,
    name: &str,
    access: REG_SAM_FLAGS,
) -> Result<()> {
    let p = wide(path);
    let mut key = HKEY::default();
    // SAFETY: 键在成功后关闭；两个宽字符串缓冲在调用期间有效。
    unsafe {
        if RegOpenKeyExW(root, PCWSTR(p.as_ptr()), None, access, &mut key) != ERROR_SUCCESS {
            return Ok(());
        }
        let n = wide(name);
        let rc = RegDeleteValueW(key, PCWSTR(n.as_ptr()));
        let _ = RegCloseKey(key);
        // 2 = ERROR_FILE_NOT_FOUND
        if rc != ERROR_SUCCESS && rc.0 != 2 {
            anyhow::bail!("RegDeleteValueW({path}\\{name}) 失败：{}", rc.0);
        }
    }
    Ok(())
}

/// 读一个 REG_SZ 值；键或值不存在返回错误。
pub(crate) fn query_string(root: HKEY, path: &str, name: &str) -> Result<String> {
    let p = wide(path);
    let mut key = HKEY::default();
    // SAFETY: 缓冲按 API 报告的长度分配；键在本函数内关闭。
    unsafe {
        if RegOpenKeyExW(root, PCWSTR(p.as_ptr()), None, KEY_QUERY_VALUE, &mut key) != ERROR_SUCCESS
        {
            anyhow::bail!("键不存在：{path}");
        }
        let n = wide(name);
        let mut size = 0u32;
        if RegQueryValueExW(key, PCWSTR(n.as_ptr()), None, None, None, Some(&mut size))
            != ERROR_SUCCESS
        {
            let _ = RegCloseKey(key);
            anyhow::bail!("值不存在：{path}\\{name}");
        }
        let mut buf = vec![0u8; size as usize];
        let rc = RegQueryValueExW(
            key,
            PCWSTR(n.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if rc != ERROR_SUCCESS {
            anyhow::bail!("读取失败：{path}\\{name}");
        }
        let u16s: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|c| *c != 0)
            .collect();
        Ok(String::from_utf16_lossy(&u16s))
    }
}

/// 安装三条动词：文件右键、文件夹右键、桌面空白右键。
///
/// `exe` 必须是当前可执行文件的完整路径（绿色版移动后要重装一次，设置页会显示当前注册的路径）。
pub fn install(exe: &str) -> Result<()> {
    let quoted = format!("\"{exe}\"");
    // 文件 / 文件夹：用 Desop 打开（进文件托盘）
    for menu in [FILE_MENU, DIR_MENU] {
        set_string(HKEY_CURRENT_USER, menu, "", "用 Desop 打开")?;
        set_string(HKEY_CURRENT_USER, menu, "Icon", exe)?;
        set_string(
            HKEY_CURRENT_USER,
            &format!("{menu}\\command"),
            "",
            &format!("{quoted} --open \"%1\""),
        )?;
    }
    // 桌面空白：没有文件参数，直接开设置
    set_string(HKEY_CURRENT_USER, BG_MENU, "", "Desop 设置")?;
    set_string(HKEY_CURRENT_USER, BG_MENU, "Icon", exe)?;
    set_string(
        HKEY_CURRENT_USER,
        &format!("{BG_MENU}\\command"),
        "",
        &format!("{quoted} --settings"),
    )?;
    tracing::info!(exe, "资源管理器右键菜单已注册");
    Ok(())
}

/// 已注册时返回命令行的可执行路径（用于设置页显示现状）。
pub fn installed_exe() -> Option<String> {
    let p = wide(&format!("{FILE_MENU}\\command"));
    let mut key = HKEY::default();
    // SAFETY: 输出缓冲在成功后才解释；键在本函数内关闭。
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(p.as_ptr()),
            None,
            KEY_QUERY_VALUE,
            &mut key,
        ) != ERROR_SUCCESS
        {
            return None;
        }
        let mut size = 0u32;
        let name = wide("");
        if RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        ) != ERROR_SUCCESS
        {
            let _ = RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if rc != ERROR_SUCCESS {
            return None;
        }
        let u16s: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|c| *c != 0)
            .collect();
        let cmd = String::from_utf16_lossy(&u16s);
        // 命令行形如 "C:\...\desop.exe" --open "%1"：取引号里的部分
        let exe = cmd
            .trim_start_matches('"')
            .split('"')
            .next()
            .unwrap_or("")
            .to_string();
        if exe.is_empty() {
            None
        } else {
            Some(exe)
        }
    }
}

pub fn uninstall() -> Result<()> {
    for menu in [FILE_MENU, DIR_MENU, BG_MENU] {
        let p = wide(menu);
        // SAFETY: 键不存在时返回 ERROR_FILE_NOT_FOUND，视为已卸载。
        unsafe {
            let rc = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()));
            if rc != ERROR_SUCCESS && rc.0 != 2 {
                anyhow::bail!("RegDeleteTreeW({menu}) 失败：{}", rc.0);
            }
        }
    }
    tracing::info!("资源管理器右键菜单已卸载");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verb_paths_are_under_hkcu_classes() {
        for p in [FILE_MENU, DIR_MENU, BG_MENU] {
            assert!(p.starts_with("Software\\Classes\\"), "{p} 不在 Classes 下");
            assert!(p.ends_with("Desop"), "{p} 的动词名不是 Desop");
        }
    }
}
