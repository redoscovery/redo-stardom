use stardom_core::company::OfficeTier;
use stardom_core::gig::GigCategory;
use stardom_core::persona::ImageTag;
use stardom_core::stats::RecognitionTier;
use stardom_core::training::SkillTarget;

pub fn office_tier_text(tier: OfficeTier) -> &'static str {
    match tier {
        OfficeTier::Starter => "簡陋",
        OfficeTier::Standard => "標準",
        OfficeTier::Premium => "高級",
        OfficeTier::Luxury => "豪華",
    }
}

pub fn recognition_tier_text(tier: RecognitionTier) -> &'static str {
    match tier {
        RecognitionTier::Unknown => "無名",
        RecognitionTier::Newcomer => "新人",
        RecognitionTier::Rising => "崛起",
        RecognitionTier::Established => "成名",
        RecognitionTier::Star => "明星",
        RecognitionTier::Superstar => "巨星",
    }
}

pub fn image_tag_text(tag: ImageTag) -> &'static str {
    match tag {
        ImageTag::Pure => "清純",
        ImageTag::Sexy => "性感",
        ImageTag::Cool => "酷帥",
        ImageTag::Intellectual => "知性",
        ImageTag::Funny => "搞笑",
        ImageTag::Mysterious => "神秘",
    }
}

pub fn skill_text(skill: SkillTarget) -> &'static str {
    match skill {
        SkillTarget::Vocal => "歌藝",
        SkillTarget::Acting => "演技",
        SkillTarget::Dance => "舞藝",
        SkillTarget::Poise => "儀態",
        SkillTarget::Eloquence => "口才",
        SkillTarget::Creativity => "創作",
    }
}

pub fn gig_category_text(cat: GigCategory) -> &'static str {
    match cat {
        GigCategory::Music => "音樂",
        GigCategory::FilmTv => "影視",
        GigCategory::Modeling => "模特",
        GigCategory::Variety => "綜藝",
        GigCategory::Endorsement => "代言",
        GigCategory::Creative => "創作",
    }
}
