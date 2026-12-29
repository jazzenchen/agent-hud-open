//! Find the selected GUI service for a new conversation, which has no owner yet.
use super::{running::Server, service, Endpoint};
use agent_hud_agents::{antigravity, brand::Choice, split};

pub(crate) fn app_start_endpoint() -> Result<Option<Endpoint>, String> {
    let choice = crate::brand::chosen(&antigravity::brand::BRAND);
    let Some(server) = select_server(super::running::servers()?, choice)? else {
        return Ok(None);
    };
    let name = app_name(server.client);
    service()?
        .verify_servers(vec![server])
        .pop()
        .map(Some)
        .ok_or_else(|| format!("The running {name} service could not be verified"))
}

/// Select exactly the pinned application. Automatic mode prefers Desktop to
/// IDE if the caller reaches the GUI route; the CLI has its own start path.
fn select_server(servers: Vec<Server>, choice: Choice) -> Result<Option<Server>, String> {
    let desktop = antigravity::AGENT.id;
    let ide = split::ANTIGRAVITY_IDE;
    let client = match choice {
        Choice::Desktop => desktop,
        Choice::Ide => ide,
        Choice::Cli => return Ok(None),
        Choice::Smart if servers.iter().any(|server| server.client == desktop) => desktop,
        Choice::Smart => ide,
    };
    let mut candidates = servers.into_iter().filter(|server| server.client == client);
    let selected = candidates.next();
    if candidates.next().is_some() {
        return Err(format!(
            "More than one {} service is running",
            app_name(client)
        ));
    }
    Ok(selected)
}

fn app_name(client: &str) -> &'static str {
    if client == split::ANTIGRAVITY_IDE {
        "Antigravity IDE"
    } else {
        "Antigravity Desktop"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(pid: u32, client: &'static str) -> Server {
        let mut server = Server::of(pid, "fixture", None);
        server.client = client;
        server
    }

    fn three() -> Vec<Server> {
        vec![
            server(1, antigravity::AGENT.id),
            server(2, split::ANTIGRAVITY_IDE),
            server(3, split::ANTIGRAVITY_CLI),
        ]
    }

    #[test]
    fn all_three_clients_can_run_while_each_gui_start_selects_its_own_service() {
        for (choice, pid) in [(Choice::Desktop, 1), (Choice::Ide, 2), (Choice::Smart, 1)] {
            assert_eq!(select_server(three(), choice).unwrap().unwrap().pid, pid);
        }
        assert!(select_server(three(), Choice::Cli).unwrap().is_none());

        let without_desktop = three()
            .into_iter()
            .filter(|server| server.pid != 1)
            .collect();
        assert_eq!(
            select_server(without_desktop, Choice::Smart)
                .unwrap()
                .unwrap()
                .pid,
            2
        );
    }

    #[test]
    fn duplicate_instances_of_the_selected_client_stay_ambiguous() {
        let mut servers = three();
        servers.push(server(4, split::ANTIGRAVITY_IDE));
        assert!(select_server(servers, Choice::Ide).is_err());

        let only_desktop = vec![server(1, antigravity::AGENT.id)];
        assert!(select_server(only_desktop, Choice::Ide).unwrap().is_none());
    }
}
