#pragma once

#include <functional>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace check {

struct Case {
    const char* name;
    std::function<void()> body;
};

inline std::vector<Case>& cases() {
    static std::vector<Case> all;
    return all;
}

inline int& failures() {
    static int count = 0;
    return count;
}

struct Register {
    Register(const char* name, std::function<void()> body) {
        cases().push_back({name, std::move(body)});
    }
};

inline void fail(const std::string& what, const char* file, int line) {
    failures()++;
    std::cerr << "  " << file << ":" << line << ": " << what << "\n";
}

template <typename A, typename B>
void equal(const A& actual, const B& expected, const char* expr, const char* file, int line) {
    if(actual == expected) {
        return;
    }

    std::ostringstream msg;
    msg << expr << "\n    got:      " << actual << "\n    expected: " << expected;
    fail(msg.str(), file, line);
}

inline int run() {
    int failed_cases = 0;
    for(const auto& c : cases()) {
        int before = failures();
        try {
            c.body();
        } catch(const std::exception& e) {
            fail(std::string("threw: ") + e.what(), c.name, 0);
        }

        bool ok = failures() == before;
        failed_cases += ok ? 0 : 1;
        std::cout << (ok ? "  ok    " : "  FAIL  ") << c.name << "\n";
    }

    std::cout << "\n" << cases().size() - failed_cases << "/" << cases().size() << " passed\n";

    return failed_cases == 0 ? 0 : 1;
}

}

#define CHECK_JOIN2(a, b) a##b
#define CHECK_JOIN(a, b) CHECK_JOIN2(a, b)
#define TEST(name) \
    static void name(); \
    static check::Register CHECK_JOIN(reg_, name)(#name, name); \
    static void name()
#define EXPECT_EQ(actual, expected) check::equal((actual), (expected), #actual, __FILE__, __LINE__)
#define EXPECT_TRUE(cond) check::equal(bool(cond), true, #cond, __FILE__, __LINE__)
#define EXPECT_THROWS(expr) \
    do { \
        bool threw_ = false; \
        try { \
            expr; \
        } catch(...) { \
            threw_ = true; \
        } \
        check::equal(threw_, true, "throws: " #expr, __FILE__, __LINE__); \
    } while(0)
