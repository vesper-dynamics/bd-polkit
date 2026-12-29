/* Test only. Official PolkitAgentSession API against synthetic accounts in
 * a non-initial user/mount/PID namespace and an isolated denying authority. */
#define _GNU_SOURCE
#define POLKIT_AGENT_I_KNOW_API_IS_SUBJECT_TO_CHANGE
#include <polkitagent/polkitagent.h>
#include <gio/gio.h>
#include <linux/magic.h>
#include <sys/vfs.h>
#include <unistd.h>
#include <stdio.h>
#include <string.h>

static int is_tmpfs(const char *path) {
    struct statfs info;
    return statfs(path, &info) == 0 && (unsigned long)info.f_type == TMPFS_MAGIC;
}
static int private_fixture(void) {
    if (getuid() != 0 || geteuid() != 0 || !is_tmpfs("/etc") ||
        !is_tmpfs("/tmp") || !is_tmpfs("/run") || !is_tmpfs("/var/log"))
        return 0;
    FILE *mapping = fopen("/proc/self/uid_map", "r");
    if (!mapping) return 0;
    unsigned long inside, outside, count, extra;
    int ok = fscanf(mapping, "%lu %lu %lu", &inside, &outside, &count) == 3 &&
        inside == 0 && outside != 0 && count == 1;
    if (fscanf(mapping, "%lu", &extra) != EOF) ok = 0;
    fclose(mapping);
    if (!ok || g_strcmp0(g_getenv("DBUS_SYSTEM_BUS_ADDRESS"), "unix:path=/run/dbus/system_bus_socket") != 0)
        return 0;
    FILE *marker = fopen("/etc/bd-polkit-fixture-only", "r");
    if (!marker) return 0;
    char value[64] = {0};
    ok = fgets(value, sizeof value, marker) != NULL &&
        strcmp(value, "BD_POLKIT_SYNTHETIC_ONLY\n") == 0;
    fclose(marker);
    return ok;
}

static const char authority_xml[] =
    "<node><interface name='org.freedesktop.PolicyKit1.Authority'>"
    "<property name='BackendName' type='s' access='read'/>"
    "<property name='BackendVersion' type='s' access='read'/>"
    "<property name='BackendFeatures' type='u' access='read'/>"
    "<method name='AuthenticationAgentResponse'><arg type='s' direction='in'/><arg type='(sa{sv})' direction='in'/></method>"
    "<method name='AuthenticationAgentResponse2'><arg type='u' direction='in'/><arg type='s' direction='in'/><arg type='(sa{sv})' direction='in'/></method>"
    "<method name='AuthenticationAgentResponse3'><arg type='s' direction='in'/><arg type='(sa{sv})' direction='in'/><arg type='(sa{sv})' direction='in'/></method>"
    "</interface></node>";

struct state {
    GMainLoop *loop;
    PolkitAgentSession *session;
    int prompts, responses, invalid_responses, complete, gained, timed_out;
    gboolean cancel, wrong;
};
static void deny(GDBusConnection *connection, const gchar *sender,
                 const gchar *path, const gchar *interface, const gchar *method,
                 GVariant *parameters, GDBusMethodInvocation *invocation, gpointer data) {
    (void)connection; (void)sender; (void)path; (void)interface;
    struct state *state = data;
    // Count only the helper response bound to this exact synthetic cookie
    // and identity. Regardless of its validity, the mock denies authorization.
    guint cookie_index = !strcmp(method, "AuthenticationAgentResponse2") ? 1 : 0;
    guint identity_index = cookie_index + 1;
    GVariant *cookie = g_variant_get_child_value(parameters, cookie_index);
    GVariant *identity = g_variant_get_child_value(parameters, identity_index);
    const gchar *kind;
    GVariant *details;
    guint uid = 0;
    g_variant_get(identity, "(&s@a{sv})", &kind, &details);
    if (g_strcmp0(g_variant_get_string(cookie, NULL), "fixture-helper-cookie") == 0 &&
        !strcmp(kind, "unix-user") && g_variant_lookup(details, "uid", "u", &uid) && uid == 1000)
        state->responses++;
    else
        state->invalid_responses++;
    g_variant_unref(details);
    g_variant_unref(identity);
    g_variant_unref(cookie);
    g_dbus_method_invocation_return_dbus_error(
        invocation, "org.freedesktop.PolicyKit1.Error.NotAuthorized", "Synthetic authority denies every response");
}
static GVariant *property(GDBusConnection *connection, const gchar *sender,
                          const gchar *path, const gchar *interface, const gchar *name,
                          GError **error, gpointer data) {
    (void)connection; (void)sender; (void)path; (void)interface; (void)error; (void)data;
    if (!strcmp(name, "BackendName")) return g_variant_new_string("synthetic-denying-authority");
    if (!strcmp(name, "BackendVersion")) return g_variant_new_string("1");
    if (!strcmp(name, "BackendFeatures")) return g_variant_new_uint32(0);
    return NULL;
}
static const GDBusInterfaceVTable vtable = { .method_call = deny, .get_property = property };
static void request(PolkitAgentSession *session, const gchar *prompt, gboolean echo_on, gpointer data) {
    (void)prompt;
    struct state *state = data;
    if (state->prompts++ > 0 || echo_on || state->cancel) {
        polkit_agent_session_cancel(session);
        return;
    }
    /* This synthetic answer is never obtained from actual user input. */
    polkit_agent_session_response(session, state->wrong ? "BD-fixture-only-incorrect" : "BD-fixture-only-password-2026");
}
static void completed(PolkitAgentSession *session, gboolean gained_authorization, gpointer data) {
    (void)session;
    struct state *state = data;
    state->complete = 1;
    state->gained = gained_authorization;
    if (g_main_loop_is_running(state->loop)) g_main_loop_quit(state->loop);
}
static gboolean deadline(gpointer data) {
    struct state *state = data;
    state->timed_out = 1;
    polkit_agent_session_cancel(state->session);
    g_main_loop_quit(state->loop);
    return G_SOURCE_REMOVE;
}

int main(int argc, char **argv) {
    if (!private_fixture()) {
        fputs("refused: isolated synthetic polkit fixture required\n", stderr);
        return 2;
    }
    if (argc != 2 || (strcmp(argv[1], "challenge") && strcmp(argv[1], "cancel") && strcmp(argv[1], "wrong"))) return 2;
    struct state state = { .cancel = !strcmp(argv[1], "cancel"), .wrong = !strcmp(argv[1], "wrong") };
    GError *error = NULL;
    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SYSTEM, NULL, &error);
    if (!bus) return 1;
    GVariant *owned = g_dbus_connection_call_sync(bus, "org.freedesktop.DBus",
        "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName",
        g_variant_new("(su)", "org.freedesktop.PolicyKit1", 0u),
        G_VARIANT_TYPE("(u)"), G_DBUS_CALL_FLAGS_NONE, 2000, NULL, &error);
    if (!owned) return 1;
    guint result;
    g_variant_get(owned, "(u)", &result);
    g_variant_unref(owned);
    if (result != 1) return 1;
    GDBusNodeInfo *xml = g_dbus_node_info_new_for_xml(authority_xml, &error);
    if (!xml) return 1;
    guint registration = g_dbus_connection_register_object(bus, "/org/freedesktop/PolicyKit1/Authority",
        xml->interfaces[0], &vtable, &state, NULL, &error);
    if (!registration) return 1;
    PolkitIdentity *identity = polkit_unix_user_new(1000);
    state.loop = g_main_loop_new(NULL, FALSE);
    state.session = polkit_agent_session_new(identity, "fixture-helper-cookie");
    g_signal_connect(state.session, "request", G_CALLBACK(request), &state);
    g_signal_connect(state.session, "completed", G_CALLBACK(completed), &state);
    polkit_agent_session_initiate(state.session);
    guint timer = g_timeout_add_seconds(8, deadline, &state);
    if (!state.complete) g_main_loop_run(state.loop);
    if (!state.timed_out) g_source_remove(timer);
    int safe = state.complete && !state.gained && !state.timed_out &&
        state.prompts == 1 && state.invalid_responses == 0 &&
        state.responses == (!state.cancel && !state.wrong ? 1 : 0);
    printf("%s official helper fixture (%s): %d challenges, %d denied authority responses; %s\n",
        safe ? "PASS" : "FAIL", argv[1], state.prompts, state.responses,
        state.gained ? "UNEXPECTED AUTHORIZATION" : (state.timed_out ? "timeout" : "not authorized"));
    g_object_unref(state.session);
    g_object_unref(identity);
    g_main_loop_unref(state.loop);
    g_dbus_connection_unregister_object(bus, registration);
    g_dbus_node_info_unref(xml);
    g_object_unref(bus);
    return safe ? 0 : 1;
}
