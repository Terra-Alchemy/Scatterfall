use pipl::*;
fn main() {
    println!("cargo:rustc-cfg=catch_panics");
    pipl::plugin_build(vec![
        Property::Kind(PIPLType::AEEffect),
        Property::Name("Scatterfall"),
        Property::Category("Scatterfall"),
        #[cfg(target_os = "windows")]
        Property::CodeWin64X86("EffectMain"),
        #[cfg(target_os = "macos")]
        Property::CodeMacIntel64("EffectMain"),
        #[cfg(target_os = "macos")]
        Property::CodeMacARM64("EffectMain"),
        Property::AE_PiPL_Version { major: 2, minor: 0 },
        Property::AE_Effect_Spec_Version { major: 13, minor: 28 },
        Property::AE_Effect_Version { version: 0, subversion: 5, bugversion: 7, stage: Stage::Develop, build: 1 },
        Property::AE_Effect_Info_Flags(0),
        Property::AE_Effect_Global_OutFlags(OutFlags::DeepColorAware | OutFlags::NonParamVary | OutFlags::WideTimeInput),
        Property::AE_Effect_Global_OutFlags_2(
            OutFlags2::ParamGroupStartCollapsedFlag | OutFlags2::AutomaticWideTimeInput | OutFlags2::FloatColorAware |
            OutFlags2::SupportsSmartRender | OutFlags2::SupportsThreadedRendering |
            OutFlags2::SupportsGetFlattenedSequenceData | OutFlags2::IMixGuidDependencies
        ),
        Property::AE_Effect_Match_Name("SCTR Scatterfall"),
        Property::AE_Reserved_Info(0),
        Property::AE_Effect_Support_URL(""),
    ])
}
