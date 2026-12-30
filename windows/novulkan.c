/* Leerer Ersatz fuer vulkan-1.dll, siehe without_vulkan() in src/mpv.rs. Er meldet, dass es kein Vulkan gibt. Benutzt wird er nur auf
   Rechnern, denen die echte Datei fehlt. */
#define FAIL(name) __declspec(dllexport) int name(void) { return -3; } /* VK_ERROR_INITIALIZATION_FAILED */
#define NONE(name) __declspec(dllexport) void name(void) {}
__declspec(dllexport) void *vkGetInstanceProcAddr(void *instance, const char *name) { (void)instance; (void)name; return 0; }
FAIL(vkCreateInstance)
FAIL(vkCreateDisplayPlaneSurfaceKHR)
FAIL(vkEnumeratePhysicalDevices)
FAIL(vkGetDisplayModePropertiesKHR)
FAIL(vkGetDisplayPlaneSupportedDisplaysKHR)
FAIL(vkGetPhysicalDeviceDisplayPlanePropertiesKHR)
FAIL(vkGetPhysicalDeviceDisplayPropertiesKHR)
NONE(vkGetPhysicalDeviceProperties)
NONE(vkGetPhysicalDeviceProperties2)
NONE(vkGetPhysicalDeviceQueueFamilyProperties2)
