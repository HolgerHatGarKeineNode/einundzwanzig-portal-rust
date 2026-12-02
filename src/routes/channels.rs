use laravel::broadcast::Channels;

/// Deliberately empty, like the PHP app's: the portal broadcasts on public channels only, which
/// subscribe without asking the application, so a rule here would only suggest protection.
pub fn routes(_channel: &mut Channels) {}
