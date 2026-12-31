// Tells Glide which cursor shape Hyprland was asked to show.
#include <hyprland/src/plugins/PluginAPI.hpp>
#include <hyprland/src/ipc/s2/S2.hpp>
#include <stdexcept>
#include <string>

static CFunctionHook* hook = nullptr;
using Original = void (*)(void*, const std::string&, bool);

static void onShape(void* self, const std::string& name, bool force) {
    static std::string last;
    if (name != last) {
        last = name;
        IPC::Socket2::sock()->postEvent({"cursorshape", name});
    }
    ((Original)hook->m_original)(self, name, force);
}

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    // refuse to load if built for a different Hyprland
    if (std::string{__hyprland_api_get_hash()} != __hyprland_api_get_client_hash())
        throw std::runtime_error("version mismatch");

    for (auto& match : HyprlandAPI::findFunctionsByName(handle, "setCursorFromName")) {
        if (match.demangled.find("IHyprRenderer::") != std::string::npos)
            hook = HyprlandAPI::createFunctionHook(handle, match.address, (void*)onShape);
    }
    if (!hook || !hook->hook())
        throw std::runtime_error("could not hook setCursorFromName");

    return {"glide-shape", "Reports the cursor shape", "Shreyas", "0.1"};
}

APICALL EXPORT void PLUGIN_EXIT() {}
