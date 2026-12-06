#include "fcitx5_shim.hpp"

#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/candidatelist.h>
#include <fcitx/candidateword.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/instance.h>
#include <fcitx/text.h>

#include <memory>
#include <sstream>
#include <string>

namespace banglakey {

class BanglaKeyCandidateWord final : public fcitx::CandidateWord {
public:
    BanglaKeyCandidateWord(fcitx::Text text, std::string word)
        : CandidateWord(std::move(text)), word_(std::move(word)) {}

    void select(fcitx::InputContext *ic) const override {
        ic->commitString(word_);
        ic->inputPanel().reset();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    }

private:
    std::string word_;
};

class BanglaKeyEngine final : public fcitx::InputMethodEngineV2 {
public:
    explicit BanglaKeyEngine(fcitx::Instance *instance)
        : instance_(instance),
          handle_(banglakey_fcitx5_create("avro-phonetic")) {}

    ~BanglaKeyEngine() override {
        if (handle_) {
            banglakey_fcitx5_destroy(handle_);
            handle_ = nullptr;
        }
    }

    void activate(const fcitx::InputMethodEntry &entry,
                  fcitx::InputContextEvent &event) override {
        (void)event;
        if (handle_) {
            banglakey_fcitx5_switch_layout(handle_, entry.uniqueName().c_str());
        }
    }

    void keyEvent(const fcitx::InputMethodEntry &entry,
                  fcitx::KeyEvent &keyEvent) override {
        (void)entry;
        if (!handle_ || keyEvent.isRelease()) {
            return;
        }

        const auto states = keyEvent.key().states();
        const BanglaKeyFfiResult res = banglakey_fcitx5_process_key(
            handle_,
            static_cast<uint32_t>(keyEvent.key().sym()),
            states.test(fcitx::KeyState::Shift),
            states.test(fcitx::KeyState::Ctrl),
            states.test(fcitx::KeyState::Alt),
            states.test(fcitx::KeyState::Mod5)
        );

        auto *ic = keyEvent.inputContext();
        if (res.commit_utf8 && res.commit_utf8[0] != '\0') {
            ic->commitString(res.commit_utf8);
        }

        auto &panel = ic->inputPanel();
        panel.reset();

        if (res.preedit_utf8 && res.preedit_utf8[0] != '\0') {
            fcitx::Text preedit(res.preedit_utf8, fcitx::TextFormatFlag::Underline);
            preedit.setCursor(static_cast<int>(std::string(res.preedit_utf8).size()));
            panel.setClientPreedit(preedit);
        }

        if (res.suggestions_tsv_utf8 && res.suggestions_tsv_utf8[0] != '\0') {
            auto candidateList = std::make_unique<fcitx::CommonCandidateList>();
            std::istringstream iss(res.suggestions_tsv_utf8);
            std::string word;
            while (std::getline(iss, word, '\t')) {
                if (!word.empty()) {
                    candidateList->append(
                        std::make_unique<BanglaKeyCandidateWord>(fcitx::Text(word), word)
                    );
                }
            }
            panel.setCandidateList(std::move(candidateList));
        }

        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);

        if (res.consumed) {
            keyEvent.filterAndAccept();
        }
        banglakey_fcitx5_free_result(res);
    }

    void reset(const fcitx::InputMethodEntry &entry,
               fcitx::InputContextEvent &event) override {
        (void)entry;
        auto *ic = event.inputContext();
        if (handle_) {
            const BanglaKeyFfiResult res = banglakey_fcitx5_commit(handle_);
            if (res.commit_utf8 && res.commit_utf8[0] != '\0') {
                ic->commitString(res.commit_utf8);
            }
            banglakey_fcitx5_free_result(res);
            banglakey_fcitx5_reset(handle_);
        }
        ic->inputPanel().reset();
        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    }

private:
    fcitx::Instance *instance_;
    BanglaKeyFcitxHandle *handle_;
};

class BanglaKeyAddonFactory final : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override {
        return new BanglaKeyEngine(manager->instance());
    }
};

} // namespace banglakey

FCITX_ADDON_FACTORY(banglakey::BanglaKeyAddonFactory)
