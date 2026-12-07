#include "fcitx5_shim.hpp"

#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/addonmanager.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/instance.h>
#include <fcitx/text.h>

#include <cstddef>
#include <cstdlib>
#include <fcntl.h>
#include <memory>
#include <mutex>
#include <sstream>
#include <string>
#include <sys/wait.h>
#include <unistd.h>

namespace keymy {

static void ensure_dynamic_island_running() {
    static std::once_flag launched;
    std::call_once(launched, []() {
        const char *display = std::getenv("DISPLAY");
        if (!display || display[0] == '\0') {
            return;
        }
        pid_t pid = ::fork();
        if (pid == 0) {
            ::setsid();
            pid_t grand = ::fork();
            if (grand == 0) {
                int devnull = ::open("/dev/null", O_RDWR);
                if (devnull >= 0) {
                    ::dup2(devnull, STDIN_FILENO);
                    ::dup2(devnull, STDOUT_FILENO);
                    ::dup2(devnull, STDERR_FILENO);
                    if (devnull > STDERR_FILENO) {
                        ::close(devnull);
                    }
                }
                ::execlp("keymy-island", "keymy-island", static_cast<char *>(nullptr));
                ::_exit(127);
            }
            ::_exit(0);
        } else if (pid > 0) {
            ::waitpid(pid, nullptr, 0);
        }
    });
}

class KeyMyCandidateWord final : public fcitx::CandidateWord {
public:
    KeyMyCandidateWord(fcitx::Text text,
                       std::string word,
                       KeyMyFcitxHandle *handle,
                       std::size_t index)
        : CandidateWord(std::move(text)),
          word_(std::move(word)),
          handle_(handle),
          index_(index) {}

    void select(fcitx::InputContext *ic) const override {
        if (handle_) {
            const KeyMyFfiResult res = keymy_fcitx5_select_candidate(handle_, index_);
            if (res.commit_utf8 && res.commit_utf8[0] != '\0') {
                ic->commitString(res.commit_utf8);
            } else {
                ic->commitString(word_);
                keymy_fcitx5_reset(handle_);
            }
            keymy_fcitx5_free_result(res);
        } else {
            ic->commitString(word_);
        }
        ic->inputPanel().reset();
        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    }

private:
    std::string word_;
    KeyMyFcitxHandle *handle_;
    std::size_t index_;
};

class KeyMyEngine final : public fcitx::InputMethodEngineV2 {
public:
    explicit KeyMyEngine(fcitx::Instance *instance)
        : instance_(instance),
          handle_(keymy_fcitx5_create("avro-phonetic")) {}

    ~KeyMyEngine() override {
        if (handle_) {
            keymy_fcitx5_destroy(handle_);
            handle_ = nullptr;
        }
    }

    void activate(const fcitx::InputMethodEntry &entry,
                  fcitx::InputContextEvent &event) override {
        (void)event;
        ensure_dynamic_island_running();
        if (handle_) {
            keymy_fcitx5_reload_layouts(handle_);
            keymy_fcitx5_switch_layout(handle_, entry.uniqueName().c_str());
        }
    }

    void keyEvent(const fcitx::InputMethodEntry &entry,
                  fcitx::KeyEvent &keyEvent) override {
        (void)entry;
        if (!handle_ || keyEvent.isRelease()) {
            return;
        }

        const auto states = keyEvent.key().states();
        // Always pass through Super/Meta desktop shortcuts.
        if (states.test(fcitx::KeyState::Super) || states.test(fcitx::KeyState::Meta)) {
            return;
        }

        const KeyMyFfiResult res = keymy_fcitx5_process_key(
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
            candidateList->setPageSize(8);
            std::istringstream iss(res.suggestions_tsv_utf8);
            std::string word;
            std::size_t idx = 0;
            while (std::getline(iss, word, '\t')) {
                if (!word.empty()) {
                    candidateList->append(
                        std::make_unique<KeyMyCandidateWord>(
                            fcitx::Text(word), word, handle_, idx)
                    );
                    ++idx;
                }
            }
            if (idx > 0) {
                const int clamped = static_cast<int>(res.selected_index < idx ? res.selected_index : 0);
                candidateList->setGlobalCursorIndex(clamped);
            }
            panel.setCandidateList(std::move(candidateList));
        }

        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);

        if (res.consumed) {
            keyEvent.filterAndAccept();
        }
        keymy_fcitx5_free_result(res);
    }

    void reset(const fcitx::InputMethodEntry &entry,
               fcitx::InputContextEvent &event) override {
        (void)entry;
        auto *ic = event.inputContext();
        if (handle_) {
            const KeyMyFfiResult res = keymy_fcitx5_commit(handle_);
            if (res.commit_utf8 && res.commit_utf8[0] != '\0') {
                ic->commitString(res.commit_utf8);
            }
            keymy_fcitx5_free_result(res);
            keymy_fcitx5_reset(handle_);
        }
        ic->inputPanel().reset();
        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    }

private:
    fcitx::Instance *instance_;
    KeyMyFcitxHandle *handle_;
};

class KeyMyAddonFactory final : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override {
        return new KeyMyEngine(manager->instance());
    }
};

} // namespace keymy

FCITX_ADDON_FACTORY(keymy::KeyMyAddonFactory)
