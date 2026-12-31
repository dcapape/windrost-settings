//! The manifest, which Windows needs and windrost ignores: it asks for the current controls, and not
//! those of Windows 95, and says that the window adapts to the scale of each screen. It is written
//! by hand so as not to need a resource compiler.

std::arch::global_asm!(
    ".section .rsrc$01, \"dr\"",
    ".balign 4",
    "0:", // Type: only RT_MANIFEST.
    ".long 0, 0, 0",
    ".short 0, 1",
    ".long 24, 0x80000000 + (1f - 0b)",
    "1:", // Number: that of programs.
    ".long 0, 0, 0",
    ".short 0, 1",
    ".long 1, 0x80000000 + (2f - 0b)",
    "2:", // Language: any.
    ".long 0, 0, 0",
    ".short 0, 1",
    ".long 0, 3f - 0b",
    "3:",
    ".rva manifest_start",
    ".long manifest_end - manifest_start, 0, 0",
    ".balign 4",
    "manifest_start:",
    ".ascii \"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\"",
    ".ascii \"<assembly xmlns='urn:schemas-microsoft-com:asm.v1' manifestVersion='1.0'>\"",
    ".ascii \"<dependency><dependentAssembly><assemblyIdentity type='win32'\"",
    ".ascii \" name='Microsoft.Windows.Common-Controls' version='6.0.0.0'\"",
    ".ascii \" processorArchitecture='amd64' publicKeyToken='6595b64144ccf1df'\"",
    ".ascii \" language='*'/></dependentAssembly></dependency>\"",
    ".ascii \"<trustInfo xmlns='urn:schemas-microsoft-com:asm.v3'><security>\"",
    ".ascii \"<requestedPrivileges><requestedExecutionLevel level='asInvoker'\"",
    ".ascii \" uiAccess='false'/></requestedPrivileges></security></trustInfo>\"",
    ".ascii \"<compatibility xmlns='urn:schemas-microsoft-com:compatibility.v1'><application>\"",
    // Windows 10 and 11.
    ".ascii \"<supportedOS Id='{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}'/>\"",
    ".ascii \"</application></compatibility>\"",
    ".ascii \"<application xmlns='urn:schemas-microsoft-com:asm.v3'><windowsSettings>\"",
    ".ascii \"<dpiAware xmlns='http://schemas.microsoft.com/SMI/2005/WindowsSettings'>\"",
    ".ascii \"true/pm</dpiAware>\"",
    ".ascii \"<dpiAwareness xmlns='http://schemas.microsoft.com/SMI/2016/WindowsSettings'>\"",
    ".ascii \"PerMonitorV2</dpiAwareness></windowsSettings></application></assembly>\"",
    "manifest_end:",
    ".balign 4",
    ".text",
);
