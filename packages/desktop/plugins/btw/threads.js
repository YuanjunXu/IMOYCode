// Rune renders each thread with the same session view as the main chat.
// The plugin owns only the tab strip, history and dismissible onboarding.
const HISTORY = "threads";
const path = (parent) => `/api/experimental/session/${parent}/side`;

module.exports.create = function (deps, env, unread) {
    const { Server, Layout, Toast, Sessions, Dialog, titles, tip } = deps;
    const openTabs = new Map();
    const t = (key) => env.I18n.T(key);

    function title(parent, id) {
        if (id === HISTORY) return t("thread.history");
        if (id?.startsWith("ses_")) return titles.Get(parent)[id] || t("thread.label");
    }

    function open(parent, thread) {
        if (thread) titles.Set(parent, { ...titles.Get(parent), [thread.id]: thread.title });
        Layout.OpenPanel("main", { sessionId: parent, instance: thread ? thread.id : HISTORY });
    }

    function failed(result) {
        Toast.Error(t("requestFailed"), result.json?.message || result.error);
    }

    async function ask(session, parent, question, oneShot) {
        if (!question) return open(parent);
        const result = await Server.RequestAsync("POST", path(parent), { question }, { server: session.serverId });
        const current = Sessions.Routed();
        if (current?.id !== session.id || current.serverId !== session.serverId) return;
        if (result.status === 400 && result.json?.kind === "side_threads_disabled") return oneShot();
        if (!result.ok || !result.json?.data?.id) return failed(result);
        Server.Invalidate(path(parent));
        open(parent, result.json.data);
    }

    function changed(event) {
        const data = event.data?.data ?? event.data;
        const id = data?.sessionID;
        const parent = openTabs.get(id);
        if (!parent || Sessions.Get(parent)?.serverId !== event.serverId) return;
        if (event.type === "session.deleted") {
            Layout.ClosePanel("main", { sessionId: parent, instance: id });
        } else {
            if (data.action === "handoff") tip.Set(false);
            if (Layout.PanelState(id, parent) !== "visible") unread[`${parent}\n${id}`] = true;
        }
        Server.Invalidate(path(parent));
        env.refresh();
    }

    function subscribe() {
        return ["session.execution.succeeded", "session.execution.failed", "session.deleted", "permission.asked"]
            .map((prefix) => Server.OnEvent(prefix, { server: "*" }).Connect(changed));
    }

    let events;
    function focus(props) {
        if (props.instance === HISTORY) {
            Server.Invalidate(path(props.sessionId));
            env.refresh();
        } else if (props.instance?.startsWith("ses_")) {
            events ??= subscribe();
            openTabs.set(props.instance, props.sessionId);
        }
    }

    function close(props) {
        const id = props.instance;
        if (id === HISTORY) return true;
        if (!id.startsWith("ses_")) return false;
        openTabs.delete(id);
        if (events && openTabs.size === 0) {
            for (const connection of events) connection.Disconnect();
            events = undefined;
        }
        const next = { ...titles.Get(props.sessionId) };
        delete next[id];
        titles.Set(props.sessionId, next);
        return true;
    }

    function render(view, props) {
        const panel = require("./thread-panel");
        if (props.instance !== HISTORY) return panel.tip(env, tip);
        const parent = props.sessionId;
        const server = Sessions.Get(parent)?.serverId;
        const refresh = () => {
            Server.Invalidate(path(parent));
            env.refresh();
        };
        const remove = async (thread) => {
            const confirmed = await Dialog.ConfirmAsync({
                title: t("thread.delete"),
                body: thread.title || t("thread.label"),
                confirmLabel: t("thread.delete"),
                destructive: true,
            });
            if (!confirmed || Sessions.Get(parent)?.serverId !== server) return;
            const id = thread.id;
            const result = await Server.RequestAsync("DELETE", `/api/session/${id}`, null, { server });
            if (!result.ok) return failed(result);
            Layout.ClosePanel("main", { sessionId: parent, instance: id });
            refresh();
        };
        return panel.history(env, Server.Resource(path(parent), 0, { server }), (thread) => open(parent, thread), remove, refresh);
    }

    return { ask, title, focus, close, render };
};
