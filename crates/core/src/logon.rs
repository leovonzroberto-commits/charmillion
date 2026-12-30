//! The task that starts the program when its user signs in.

fn plain(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Not held back, not stopped after three days, on battery too, and not with less right to the processor than others.
pub fn task(user: &str, exe: &str, args: &str) -> String {
    let (user, exe, args) = (plain(user), plain(exe), plain(args));
    format!(
        r#"<?xml version="1.0"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Abre o Charmillion logo depois de entrar no Windows.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>{args}</Arguments></Exec></Actions>
</Task>"#
    )
}
/// A few last starts, the newest first.
pub fn diary(old: &str, line: &str) -> String {
    std::iter::once(line).chain(old.lines().filter(|l| !l.trim().is_empty())).take(12).map(|l| format!("{l}\r\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_with_signs_in_them_do_not_break_it() {
        let t = task("PC\\Ana & Zé", "C:\\Users\\Ana & Zé\\charmillion.exe", "--boot");
        assert_eq!(t.matches("Ana &amp; Zé").count(), 3);
        assert!(!t.contains("Ana & "));
        for tag in ["Task", "Triggers", "Principals", "Settings", "Actions", "Exec", "Command"] {
            assert_eq!(t.matches(&format!("<{tag}")).count() >= 1, t.contains(&format!("</{tag}>")), "{tag}");
        }
    }
    #[test]
    fn the_diary_stays_short() {
        let mut d = String::new();
        (0..40).for_each(|n| d = diary(&d, &n.to_string()));
        assert_eq!(d.lines().count(), 12);
        assert_eq!(d.lines().next(), Some("39"));
    }
}
